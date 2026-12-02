use crate::cache::{DEFAULT_MAX_CACHE_ENTRIES, DnsCache};
use crate::circuit_breaker::UpstreamCircuitBreaker;
use crate::query_log::{QueryAction, QueryEvent, QueryLog};
use anyhow::{Context, Result, bail};
use dnsplane_core::model::{ResolverProfile, SplitDnsRule};
use dnsplane_core::rules::{MatchDecision, RuleMatcher};
use dnsplane_core::wire::{
    QTYPE_AAAA, QTYPE_HTTPS, QTYPE_SVCB, RCODE_NOERROR, RCODE_SERVFAIL, parse_question,
    parse_response, rewrite_txid, synthesize_empty_reply,
};
use dnsplane_probe::{BootstrapResolver, DohClient, resolve_candidate_doh_ips};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::{
    IpAddr, Ipv4Addr, SocketAddr, TcpListener as StdTcpListener, UdpSocket as StdUdpSocket,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, UdpSocket};
use tokio::sync::{Mutex as AsyncMutex, Semaphore, watch};
use tokio::task::JoinHandle;

const MAX_IN_FLIGHT_QUERIES: usize = 256;
const PROXY_STOP_TIMEOUT: Duration = Duration::from_secs(2);

const CANDIDATE_LOOPBACK_IPS: &[Ipv4Addr] = &[
    Ipv4Addr::new(127, 0, 0, 53),
    Ipv4Addr::new(127, 0, 0, 54),
    Ipv4Addr::new(127, 0, 0, 55),
    Ipv4Addr::new(127, 0, 0, 1),
];

/// Selects the first dedicated loopback IP where both UDP and TCP bind cleanly on `port`.
/// Avoids binding 0.0.0.0:53 so WSL2, Hyper-V, ICS, and Docker never collide.
pub fn pick_free_loopback_ip(port: u16) -> Result<Ipv4Addr> {
    for &ip in CANDIDATE_LOOPBACK_IPS {
        let addr = SocketAddr::new(IpAddr::V4(ip), port);
        if StdUdpSocket::bind(addr).is_ok() && StdTcpListener::bind(addr).is_ok() {
            return Ok(ip);
        }
    }
    bail!("no free loopback address available on port {port} (tried 127.0.0.53..55 and 127.0.0.1)")
}

#[derive(Debug, Clone)]
pub struct ProxyConfig {
    pub bind_addr: SocketAddr,
    pub resolvers: Vec<ResolverProfile>,
    pub rules: Vec<SplitDnsRule>,
    pub default_upstream_id: String,
    pub fallback_upstream_ids: Vec<String>,
    pub bypass_lan: bool,
    /// Optional local/DHCP gateway IP for LAN bypass queries (e.g. router IP).
    pub lan_upstream: Option<SocketAddr>,
    pub upstream_timeout_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyStats {
    pub running: bool,
    pub listen_addr: String,
    pub total_queries: u64,
    pub cache_hits: u64,
    pub cache_entries: usize,
    pub rule_matches: u64,
    pub suppressed_aaaa_or_quic: u64,
    pub failovers: u64,
    pub errors: u64,
}

struct Routing {
    resolvers: HashMap<String, ResolverProfile>,
    matcher: RuleMatcher,
    default_upstream_id: String,
    fallback_upstream_ids: Vec<String>,
    bootstrap: BootstrapResolver,
    doh: DohClient,
    last_healthy_ip: RwLock<HashMap<String, Option<IpAddr>>>,
    cache: DnsCache,
    breaker: UpstreamCircuitBreaker,
}

impl Routing {
    fn new(
        resolvers: Vec<ResolverProfile>,
        rules: Vec<SplitDnsRule>,
        default_upstream_id: String,
        fallback_upstream_ids: Vec<String>,
        bypass_lan: bool,
    ) -> Self {
        Self {
            resolvers: resolvers.into_iter().map(|r| (r.id.clone(), r)).collect(),
            matcher: RuleMatcher::new(rules, bypass_lan),
            default_upstream_id,
            fallback_upstream_ids,
            bootstrap: BootstrapResolver::new(),
            doh: DohClient::new(),
            last_healthy_ip: RwLock::new(HashMap::new()),
            cache: DnsCache::new(DEFAULT_MAX_CACHE_ENTRIES),
            breaker: UpstreamCircuitBreaker::new(2, Duration::from_secs(30)),
        }
    }
}

struct SharedState {
    routing: RwLock<Arc<Routing>>,
    lan_upstream: Option<SocketAddr>,
    upstream_timeout: Duration,
    in_flight: Arc<Semaphore>,
    log: QueryLog,
    total_queries: AtomicU64,
    cache_hits: AtomicU64,
    rule_matches: AtomicU64,
    suppressed: AtomicU64,
    failovers: AtomicU64,
    errors: AtomicU64,
}

#[derive(Clone)]
pub struct ProxyHandle {
    listen_addr: SocketAddr,
    state: Arc<SharedState>,
    shutdown_tx: watch::Sender<bool>,
    tasks: Arc<AsyncMutex<Vec<JoinHandle<()>>>>,
}

impl ProxyHandle {
    pub fn listen_addr(&self) -> SocketAddr {
        self.listen_addr
    }

    pub fn stats(&self) -> ProxyStats {
        ProxyStats {
            running: !*self.shutdown_tx.borrow(),
            listen_addr: self.listen_addr.to_string(),
            total_queries: self.state.total_queries.load(Ordering::Relaxed),
            cache_hits: self.state.cache_hits.load(Ordering::Relaxed),
            cache_entries: self.state.routing.read().cache.len(),
            rule_matches: self.state.rule_matches.load(Ordering::Relaxed),
            suppressed_aaaa_or_quic: self.state.suppressed.load(Ordering::Relaxed),
            failovers: self.state.failovers.load(Ordering::Relaxed),
            errors: self.state.errors.load(Ordering::Relaxed),
        }
    }

    pub fn query_log(&self) -> &QueryLog {
        &self.state.log
    }

    pub fn recent_queries(&self, limit: usize) -> Vec<QueryEvent> {
        self.state.log.snapshot(limit)
    }

    pub fn reload_rules(
        &self,
        resolvers: Vec<ResolverProfile>,
        rules: Vec<SplitDnsRule>,
        default_upstream_id: String,
        fallback_upstream_ids: Vec<String>,
        bypass_lan: bool,
    ) {
        let routing = Routing::new(
            resolvers,
            rules,
            default_upstream_id,
            fallback_upstream_ids,
            bypass_lan,
        );
        *self.state.routing.write() = Arc::new(routing);
    }

    pub async fn stop(&self) {
        let _ = self.shutdown_tx.send(true);
        let mut handles = {
            let mut guard = self.tasks.lock().await;
            std::mem::take(&mut *guard)
        };
        if handles.is_empty() {
            return;
        }
        let await_all = async {
            for handle in handles.iter_mut() {
                let _ = handle.await;
            }
        };
        if tokio::time::timeout(PROXY_STOP_TIMEOUT, await_all)
            .await
            .is_err()
        {
            for handle in handles {
                handle.abort();
            }
        }
    }
}

fn is_transient_udp_error(err: &std::io::Error) -> bool {
    matches!(
        err.kind(),
        ErrorKind::ConnectionReset
            | ErrorKind::ConnectionAborted
            | ErrorKind::Interrupted
            | ErrorKind::WouldBlock
            | ErrorKind::TimedOut
    ) || matches!(err.raw_os_error(), Some(10054 | 10040 | 10052))
}

pub async fn start_split_proxy(config: ProxyConfig) -> Result<ProxyHandle> {
    start_split_proxy_with_loopback_v6(config, false).await
}

pub async fn start_split_proxy_with_loopback_v6(
    config: ProxyConfig,
    listen_v6: bool,
) -> Result<ProxyHandle> {
    let udp = Arc::new(
        UdpSocket::bind(config.bind_addr)
            .await
            .with_context(|| format!("failed to bind UDP {}", config.bind_addr))?,
    );
    let actual_addr = udp.local_addr()?;
    let tcp = TcpListener::bind(actual_addr)
        .await
        .with_context(|| format!("failed to bind TCP {actual_addr}"))?;

    let mut listeners = vec![(udp, tcp)];
    if listen_v6 {
        let addr = SocketAddr::new(std::net::Ipv6Addr::LOCALHOST.into(), actual_addr.port());
        let udp = UdpSocket::bind(addr)
            .await
            .with_context(|| format!("failed to bind UDP {addr}"))?;
        let tcp = TcpListener::bind(addr)
            .await
            .with_context(|| format!("failed to bind TCP {addr}"))?;
        verify_loopback_v6(&udp, &tcp, addr)
            .await
            .context("IPv6 loopback is unavailable for DNS")?;
        listeners.push((Arc::new(udp), tcp));
    }

    let routing = Routing::new(
        config.resolvers,
        config.rules,
        config.default_upstream_id,
        config.fallback_upstream_ids,
        config.bypass_lan,
    );
    let state = Arc::new(SharedState {
        routing: RwLock::new(Arc::new(routing)),
        lan_upstream: config.lan_upstream,
        upstream_timeout: Duration::from_millis(config.upstream_timeout_ms.clamp(500, 5000)),
        in_flight: Arc::new(Semaphore::new(MAX_IN_FLIGHT_QUERIES)),
        log: QueryLog::new(),
        total_queries: AtomicU64::new(0),
        cache_hits: AtomicU64::new(0),
        rule_matches: AtomicU64::new(0),
        suppressed: AtomicU64::new(0),
        failovers: AtomicU64::new(0),
        errors: AtomicU64::new(0),
    });

    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let mut tasks = Vec::with_capacity(listeners.len() * 2);
    for (udp, tcp) in listeners {
        tasks.extend(serve_dns(udp, tcp, &state, shutdown_rx.clone()));
    }

    Ok(ProxyHandle {
        listen_addr: actual_addr,
        state,
        shutdown_tx,
        tasks: Arc::new(AsyncMutex::new(tasks)),
    })
}

// Windows filtering can allow bind(::1) while blocking local traffic.
async fn verify_loopback_v6(udp: &UdpSocket, tcp: &TcpListener, address: SocketAddr) -> Result<()> {
    tokio::time::timeout(Duration::from_secs(2), async {
        let client = UdpSocket::bind("[::1]:0").await?;
        client.connect(address).await?;
        let expected_peer = client.local_addr()?;
        let mut buf = [0u8; 16];
        client.send(b"dnsplane").await?;
        loop {
            let (n, peer) = udp.recv_from(&mut buf).await?;
            if peer == expected_peer && &buf[..n] == b"dnsplane" {
                udp.send_to(b"ready", peer).await?;
                break;
            }
        }
        let n = client.recv(&mut buf).await?;
        anyhow::ensure!(&buf[..n] == b"ready", "invalid IPv6 loopback reply");
        let stream = tokio::net::TcpStream::connect(address).await?;
        let expected_peer = stream.local_addr()?;
        loop {
            if tcp.accept().await?.1 == expected_peer {
                break;
            }
        }
        Ok(())
    })
    .await
    .context("IPv6 loopback check timed out")?
}

fn serve_dns(
    udp: Arc<UdpSocket>,
    tcp: TcpListener,
    state: &Arc<SharedState>,
    shutdown_rx: watch::Receiver<bool>,
) -> [JoinHandle<()>; 2] {
    // UDP listener loop
    let udp_task = {
        let udp_sock = Arc::clone(&udp);
        let st = Arc::clone(state);
        let mut rx = shutdown_rx.clone();
        tokio::spawn(async move {
            let mut buf = vec![0u8; 4096];
            loop {
                tokio::select! {
                    _ = rx.changed() => {
                        if *rx.borrow() { break; }
                    }
                    res = udp_sock.recv_from(&mut buf) => {
                        match res {
                            Ok((n, peer)) => {
                                let pkt = buf[..n].to_vec();
                                let sock = Arc::clone(&udp_sock);
                                let st_inner = Arc::clone(&st);
                                match st.in_flight.clone().try_acquire_owned() {
                                    Ok(permit) => {
                                        tokio::spawn(async move {
                                            let _permit = permit;
                                            let reply = handle_dns_packet(&st_inner, &pkt).await;
                                            if !reply.is_empty() {
                                                let _ = sock.send_to(&reply, peer).await;
                                            }
                                        });
                                    }
                                    Err(_) => {
                                        st_inner.errors.fetch_add(1, Ordering::Relaxed);
                                        if let Ok(reply) = synthesize_empty_reply(&pkt, RCODE_SERVFAIL) {
                                            let _ = sock.send_to(&reply, peer).await;
                                        }
                                    }
                                }
                            }
                            Err(e) if is_transient_udp_error(&e) => continue,
                            Err(_) => break,
                        }
                    }
                }
            }
        })
    };

    // TCP listener loop (RFC 1035 2-byte length prefix)
    let tcp_task = {
        let st = Arc::clone(state);
        let mut rx = shutdown_rx;
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = rx.changed() => {
                        if *rx.borrow() { break; }
                    }
                    res = tcp.accept() => {
                        if let Ok((mut stream, _)) = res {
                            let st_inner = Arc::clone(&st);
                            match st.in_flight.clone().try_acquire_owned() {
                                Ok(permit) => {
                                    tokio::spawn(async move {
                                        let _permit = permit;
                                        let mut len_buf = [0u8; 2];
                                        if !matches!(
                                            tokio::time::timeout(
                                                Duration::from_secs(5),
                                                stream.read_exact(&mut len_buf)
                                            )
                                            .await,
                                            Ok(Ok(_))
                                        ) {
                                            return;
                                        }
                                        let qlen = u16::from_be_bytes(len_buf) as usize;
                                        if !(12..=4096).contains(&qlen) {
                                            return;
                                        }
                                        let mut pkt = vec![0u8; qlen];
                                        if !matches!(
                                            tokio::time::timeout(
                                                Duration::from_secs(5),
                                                stream.read_exact(&mut pkt)
                                            )
                                            .await,
                                            Ok(Ok(_))
                                        ) {
                                            return;
                                        }
                                        let reply = handle_dns_packet(&st_inner, &pkt).await;
                                        if !reply.is_empty()
                                            && let Ok(rlen) = u16::try_from(reply.len())
                                        {
                                            let mut framed = Vec::with_capacity(2 + reply.len());
                                            framed.extend_from_slice(&rlen.to_be_bytes());
                                            framed.extend_from_slice(&reply);
                                            let _ = tokio::time::timeout(
                                                Duration::from_secs(5),
                                                stream.write_all(&framed),
                                            )
                                            .await;
                                        }
                                    });
                                }
                                Err(_) => {
                                    st_inner.errors.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                        }
                    }
                }
            }
        })
    };

    [udp_task, tcp_task]
}

async fn handle_dns_packet(state: &SharedState, query: &[u8]) -> Vec<u8> {
    let started = Instant::now();
    state.total_queries.fetch_add(1, Ordering::Relaxed);

    let question = match parse_question(query) {
        Ok(q) => q,
        Err(_) => {
            state.errors.fetch_add(1, Ordering::Relaxed);
            return synthesize_empty_reply(query, RCODE_SERVFAIL).unwrap_or_default();
        }
    };

    let routing = Arc::clone(&state.routing.read());
    let decision = routing.matcher.evaluate(&question.qname);

    // 1. Suppress AAAA or QUIC HTTPS/SVCB immediately if rule dictates (0ms, zero upstream leak).
    if let MatchDecision::Rule {
        ref rule_name,
        block_aaaa,
        strip_https_svcb,
        ..
    } = decision
    {
        if block_aaaa && question.qtype == QTYPE_AAAA {
            state.suppressed.fetch_add(1, Ordering::Relaxed);
            state.log.push(
                question.qname.clone(),
                question.qtype,
                QueryAction::SuppressedAaaa,
                Some(rule_name.clone()),
                "local-nodata".to_string(),
                started.elapsed().as_secs_f64() * 1000.0,
                true,
            );
            return synthesize_empty_reply(query, RCODE_NOERROR).unwrap_or_default();
        }
        if strip_https_svcb && matches!(question.qtype, QTYPE_HTTPS | QTYPE_SVCB) {
            state.suppressed.fetch_add(1, Ordering::Relaxed);
            state.log.push(
                question.qname.clone(),
                question.qtype,
                QueryAction::SuppressedQuic,
                Some(rule_name.clone()),
                "local-nodata".to_string(),
                started.elapsed().as_secs_f64() * 1000.0,
                true,
            );
            return synthesize_empty_reply(query, RCODE_NOERROR).unwrap_or_default();
        }
    }

    // 2. Bounded TTL cache check
    if let Some(mut cached) = routing.cache.get(&question.qname, question.qtype) {
        rewrite_txid(&mut cached, question.txid);
        state.cache_hits.fetch_add(1, Ordering::Relaxed);
        state.log.push(
            question.qname,
            question.qtype,
            QueryAction::CacheHit,
            None,
            "cache".to_string(),
            started.elapsed().as_secs_f64() * 1000.0,
            true,
        );
        return cached;
    }

    // 3. LAN / Active Directory / NCSI bypass via local gateway UDP if configured
    if matches!(decision, MatchDecision::LanBypass) {
        let lan_target = state.lan_upstream;
        if let Some(target) = lan_target
            && let Ok(reply) = forward_udp(target, query, Duration::from_millis(1200)).await
        {
            state.log.push(
                question.qname,
                question.qtype,
                QueryAction::LanBypass,
                Some("LAN Bypass".to_string()),
                target.to_string(),
                started.elapsed().as_secs_f64() * 1000.0,
                true,
            );
            return reply;
        }
    }

    // 4. Build ordered upstream candidate chain: primary -> fallbacks
    let (chain, rule_name, base_action) = match decision {
        MatchDecision::Rule {
            rule_name,
            primary_resolver_id,
            fallback_resolver_ids,
            ..
        } => {
            state.rule_matches.fetch_add(1, Ordering::Relaxed);
            let mut ids = vec![primary_resolver_id];
            ids.extend(fallback_resolver_ids);
            (ids, Some(rule_name), QueryAction::RuleRouted)
        }
        MatchDecision::DefaultUpstream | MatchDecision::LanBypass => {
            let mut ids = vec![routing.default_upstream_id.clone()];
            ids.extend(routing.fallback_upstream_ids.iter().cloned());
            (ids, None, QueryAction::DefaultRouted)
        }
    };

    // Try healthy candidates first, then open-breaker candidates as last resort.
    let primary_id = chain.first().cloned();
    let mut ordered = Vec::with_capacity(chain.len());
    let mut skipped = Vec::new();
    for id in chain {
        if routing.breaker.is_open(&id) {
            skipped.push(id);
        } else {
            ordered.push(id);
        }
    }
    ordered.extend(skipped);

    for upstream_id in &ordered {
        let profile = routing.resolvers.get(upstream_id);
        let Some(prof) = profile else {
            continue;
        };

        let mut candidate_ips = resolve_candidate_doh_ips(prof, &routing.bootstrap).await;
        if let Some(preferred) = routing.last_healthy_ip.read().get(upstream_id).copied()
            && let Some(pos) = candidate_ips.iter().position(|c| *c == preferred)
            && pos > 0
        {
            candidate_ips.swap(0, pos);
        }

        let per_try_timeout = if candidate_ips.len() > 1 {
            state.upstream_timeout.min(Duration::from_millis(1200))
        } else {
            state.upstream_timeout
        };

        let mut outcome_opt = None;
        for pinned_ip in candidate_ips {
            if let Ok(outcome) = routing
                .doh
                .query(&prof.doh_url, query, pinned_ip, per_try_timeout)
                .await
            {
                routing
                    .last_healthy_ip
                    .write()
                    .insert(upstream_id.clone(), outcome.used_ip);
                outcome_opt = Some(outcome);
                break;
            }
        }
        if outcome_opt.is_none() {
            routing.last_healthy_ip.write().remove(upstream_id);
        }

        if let Some(outcome) = outcome_opt {
            routing.breaker.record_success(upstream_id);
            let mut wire = outcome.wire_response;
            rewrite_txid(&mut wire, question.txid);
            if let Ok(parsed) = parse_response(&wire)
                && parsed.rcode == RCODE_NOERROR
            {
                routing.cache.insert(
                    &question.qname,
                    question.qtype,
                    wire.clone(),
                    parsed.min_ttl,
                );
            }
            let is_failover = primary_id.as_deref() != Some(upstream_id.as_str());
            let action = if is_failover {
                state.failovers.fetch_add(1, Ordering::Relaxed);
                QueryAction::Failover
            } else {
                base_action
            };
            state.log.push(
                question.qname,
                question.qtype,
                action,
                rule_name,
                upstream_id.clone(),
                started.elapsed().as_secs_f64() * 1000.0,
                true,
            );
            return wire;
        } else {
            routing.breaker.record_failure(upstream_id);
        }
    }

    state.errors.fetch_add(1, Ordering::Relaxed);
    state.log.push(
        question.qname,
        question.qtype,
        QueryAction::Error,
        rule_name,
        "none".to_string(),
        started.elapsed().as_secs_f64() * 1000.0,
        false,
    );
    synthesize_empty_reply(query, RCODE_SERVFAIL).unwrap_or_default()
}

async fn forward_udp(target: SocketAddr, query: &[u8], timeout: Duration) -> Result<Vec<u8>> {
    let bind_addr = if target.is_ipv6() {
        "[::]:0"
    } else {
        "0.0.0.0:0"
    };
    let sock = UdpSocket::bind(bind_addr).await?;
    sock.connect(target).await?;
    sock.send(query).await?;
    let mut buf = vec![0u8; 4096];
    let n = tokio::time::timeout(timeout, sock.recv(&mut buf)).await??;
    Ok(buf[..n].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnsplane_core::model::{ResolverCategory, TrustTier};
    use dnsplane_core::wire::{QTYPE_A, build_query};
    use tokio::net::TcpListener;
    use url::Url;

    async fn spawn_mock_doh(return_ip: [u8; 4]) -> (String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let Ok(n) = sock.read(&mut buf).await else {
                        return;
                    };
                    let req = &buf[..n];
                    let Some(pos) = req.windows(4).position(|w| w == b"\r\n\r\n") else {
                        return;
                    };
                    let q = &req[pos + 4..];
                    let mut reply = q.to_vec();
                    if reply.len() >= 12 {
                        reply[2] = 0x81;
                        reply[3] = 0x80;
                        reply[7] = 1;
                        reply.extend_from_slice(&[
                            0xC0,
                            0x0C,
                            0,
                            1,
                            0,
                            1,
                            0,
                            0,
                            0,
                            60,
                            0,
                            4,
                            return_ip[0],
                            return_ip[1],
                            return_ip[2],
                            return_ip[3],
                        ]);
                    }
                    let hdr = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        reply.len()
                    );
                    let _ = sock.write_all(hdr.as_bytes()).await;
                    let _ = sock.write_all(&reply).await;
                });
            }
        });
        (format!("http://127.0.0.1:{port}/dns-query"), handle)
    }

    fn mock_resolver(id: &str, url: String) -> ResolverProfile {
        ResolverProfile {
            id: id.to_string(),
            name: id.to_string(),
            provider: "Mock".to_string(),
            icon_id: "custom".to_string(),
            category: ResolverCategory::Custom,
            ipv4: vec![],
            ipv6: vec![],
            doh_url: url,
            dot_host: None,
            requires_http2: false,
            dynamic_bootstrap: false,
            trust_tier: TrustTier::CleanPublic,
            summary_en: String::new(),
            summary_ru: String::new(),
            trust_note_en: None,
            trust_note_ru: None,
            tags: vec![],
            builtin: false,
        }
    }

    #[tokio::test]
    async fn split_proxy_routes_suppresses_aaaa_and_quic_and_fails_over() {
        let (good_url, h1) = spawn_mock_doh([203, 0, 113, 42]).await;
        let dead_url = "http://127.0.0.1:1/dns-query".to_string();

        let cfg = ProxyConfig {
            bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            resolvers: vec![
                mock_resolver("dead-primary", dead_url),
                mock_resolver("good-fallback", good_url),
            ],
            rules: vec![SplitDnsRule {
                id: "ai".to_string(),
                name: "AI Rule".to_string(),
                enabled: true,
                domains: vec!["gemini.google.com".to_string()],
                primary_resolver_id: "dead-primary".to_string(),
                fallback_resolver_ids: vec!["good-fallback".to_string()],
                block_aaaa: true,
                strip_https_svcb: true,
                builtin: false,
            }],
            default_upstream_id: "good-fallback".to_string(),
            fallback_upstream_ids: vec![],
            bypass_lan: true,
            lan_upstream: None,
            upstream_timeout_ms: 800,
        };

        let proxy = start_split_proxy(cfg).await.unwrap();
        let addr = proxy.listen_addr();
        let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let mut buf = vec![0u8; 4096];

        // 1. AAAA suppressed -> 0ms NODATA
        let q_aaaa = build_query(0x1001, "gemini.google.com", QTYPE_AAAA).unwrap();
        client.send_to(&q_aaaa, addr).await.unwrap();
        let (n, _) = client.recv_from(&mut buf).await.unwrap();
        let r_aaaa = parse_response(&buf[..n]).unwrap();
        assert_eq!(r_aaaa.rcode, RCODE_NOERROR);
        assert!(r_aaaa.aaaa_records.is_empty());

        // 2. HTTPS (QUIC) suppressed -> 0ms NODATA
        let q_https = build_query(0x1002, "gemini.google.com", QTYPE_HTTPS).unwrap();
        client.send_to(&q_https, addr).await.unwrap();
        let (n, _) = client.recv_from(&mut buf).await.unwrap();
        let r_https = parse_response(&buf[..n]).unwrap();
        assert_eq!(r_https.rcode, RCODE_NOERROR);

        // 3. A query fails over from dead-primary to good-fallback
        let q_a = build_query(0x1003, "gemini.google.com", QTYPE_A).unwrap();
        client.send_to(&q_a, addr).await.unwrap();
        let (n, _) = client.recv_from(&mut buf).await.unwrap();
        let r_a = parse_response(&buf[..n]).unwrap();
        assert_eq!(r_a.a_records, vec![Ipv4Addr::new(203, 0, 113, 42)]);

        // 4. Second A query hits cache
        let q_a2 = build_query(0x1004, "gemini.google.com", QTYPE_A).unwrap();
        client.send_to(&q_a2, addr).await.unwrap();
        let (n, _) = client.recv_from(&mut buf).await.unwrap();
        let r_a2 = parse_response(&buf[..n]).unwrap();
        assert_eq!(r_a2.txid, 0x1004);
        assert_eq!(r_a2.a_records, vec![Ipv4Addr::new(203, 0, 113, 42)]);

        let stats = proxy.stats();
        assert_eq!(stats.suppressed_aaaa_or_quic, 2);
        assert_eq!(stats.failovers, 1);
        assert_eq!(stats.cache_hits, 1);
        assert_eq!(proxy.recent_queries(10).len(), 4);

        proxy.stop().await;
        h1.abort();
    }

    #[tokio::test]
    async fn ipv6_loopback_serves_dns_or_rejects_unusable_transport() {
        tokio::time::timeout(Duration::from_secs(10), async {
            let (url, server) = spawn_mock_doh([192, 0, 2, 7]).await;
            // Measure host policy independently of the proxy implementation.
            let reference_udp = UdpSocket::bind("[::1]:0").await.unwrap();
            let sender = UdpSocket::bind("[::1]:0").await.unwrap();
            let mut probe = [0; 1];
            let udp_ok = tokio::time::timeout(Duration::from_secs(1), async {
                sender.send_to(&[1], reference_udp.local_addr()?).await?;
                reference_udp.recv_from(&mut probe).await
            })
            .await
            .is_ok_and(|r| r.is_ok());
            let reference_tcp = TcpListener::bind("[::1]:0").await.unwrap();
            let tcp_ok = tokio::time::timeout(
                Duration::from_secs(1),
                tokio::net::TcpStream::connect(reference_tcp.local_addr().unwrap()),
            )
            .await
            .is_ok_and(|r| r.is_ok());
            let started = start_split_proxy_with_loopback_v6(
                ProxyConfig {
                    bind_addr: "127.0.0.1:0".parse().unwrap(),
                    resolvers: vec![mock_resolver("test", url)],
                    rules: vec![],
                    default_upstream_id: "test".into(),
                    fallback_upstream_ids: vec![],
                    bypass_lan: false,
                    lan_upstream: None,
                    upstream_timeout_ms: 3000,
                },
                true,
            )
            .await;
            if !udp_ok || !tcp_ok {
                assert!(
                    std::env::var_os("DNSPLANE_REQUIRE_IPV6_LOOPBACK").is_none(),
                    "IPv6 loopback required for this run: reference UDP={udp_ok}, TCP={tcp_ok}"
                );
                assert!(
                    started
                        .err()
                        .is_some_and(|e| e.to_string().contains("IPv6 loopback is unavailable"))
                );
                server.abort();
                return;
            }
            let proxy = started.unwrap();
            let address = SocketAddr::new(
                std::net::Ipv6Addr::LOCALHOST.into(),
                proxy.listen_addr().port(),
            );
            let query = build_query(3, "dualstack.example", QTYPE_A).unwrap();
            let udp = UdpSocket::bind("[::1]:0").await.unwrap();
            udp.connect(address).await.unwrap();
            udp.send(&query).await.unwrap();
            let mut buf = [0; 512];
            let n = udp.recv(&mut buf).await.unwrap();
            assert_eq!(
                parse_response(&buf[..n]).unwrap().a_records,
                [Ipv4Addr::new(192, 0, 2, 7)]
            );
            let mut tcp = tokio::net::TcpStream::connect(address).await.unwrap();
            tcp.write_u16(query.len() as u16).await.unwrap();
            tcp.write_all(&query).await.unwrap();
            let len = tcp.read_u16().await.unwrap() as usize;
            tcp.read_exact(&mut buf[..len]).await.unwrap();
            assert_eq!(
                parse_response(&buf[..len]).unwrap().a_records,
                [Ipv4Addr::new(192, 0, 2, 7)]
            );
            proxy.stop().await;
            server.abort();
        })
        .await
        .expect("IPv6 loopback test timed out");
    }

    #[tokio::test]
    async fn reload_isolates_late_answers_from_the_new_cache() {
        tokio::time::timeout(Duration::from_secs(10), async {
            let (old_url, old_server) = spawn_mock_doh([192, 0, 2, 1]).await;
            let (new_url, new_server) = spawn_mock_doh([192, 0, 2, 2]).await;
            let gate = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let old = mock_resolver(
                "selected",
                format!("http://{}/dns-query", gate.local_addr().unwrap()),
            );
            let proxy = start_split_proxy(ProxyConfig {
                bind_addr: "127.0.0.1:0".parse().unwrap(),
                resolvers: vec![old],
                rules: vec![],
                default_upstream_id: "selected".into(),
                fallback_upstream_ids: vec![],
                bypass_lan: false,
                lan_upstream: None,
                upstream_timeout_ms: 5000,
            })
            .await
            .unwrap();
            let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
            client.connect(proxy.listen_addr()).await.unwrap();
            let query = build_query(1, "reload.example", QTYPE_A).unwrap();
            client.send(&query).await.unwrap();
            let (mut pending, _) = gate.accept().await.unwrap();
            proxy.reload_rules(
                vec![mock_resolver("selected", new_url)],
                vec![],
                "selected".into(),
                vec![],
                false,
            );

            let port = Url::parse(&old_url).unwrap().port().unwrap();
            let relay = tokio::spawn(async move {
                let mut old = tokio::net::TcpStream::connect(("127.0.0.1", port))
                    .await
                    .unwrap();
                tokio::io::copy_bidirectional(&mut pending, &mut old)
                    .await
                    .unwrap();
            });
            let mut buf = [0; 512];
            let n = client.recv(&mut buf).await.unwrap();
            assert_eq!(
                parse_response(&buf[..n]).unwrap().a_records,
                [Ipv4Addr::new(192, 0, 2, 1)]
            );
            client.send(&query).await.unwrap();
            let n = client.recv(&mut buf).await.unwrap();
            assert_eq!(
                parse_response(&buf[..n]).unwrap().a_records,
                [Ipv4Addr::new(192, 0, 2, 2)]
            );
            proxy.stop().await;
            relay.abort();
            old_server.abort();
            new_server.abort();
        })
        .await
        .expect("proxy reload test timed out");
    }

    #[test]
    fn identifies_transient_windows_udp_errors() {
        assert!(is_transient_udp_error(&std::io::Error::from(
            ErrorKind::ConnectionReset
        )));
        assert!(is_transient_udp_error(&std::io::Error::from_raw_os_error(
            10054
        )));
        assert!(is_transient_udp_error(&std::io::Error::from_raw_os_error(
            10040
        )));
        assert!(!is_transient_udp_error(&std::io::Error::from(
            ErrorKind::PermissionDenied
        )));
    }

    #[tokio::test]
    async fn counts_failover_even_when_primary_circuit_breaker_is_open() {
        let (good_url, h1) = spawn_mock_doh([203, 0, 113, 99]).await;
        let dead_url = "http://127.0.0.1:1/dns-query".to_string();

        let cfg = ProxyConfig {
            bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            resolvers: vec![
                mock_resolver("dead-primary", dead_url),
                mock_resolver("good-fallback", good_url),
            ],
            rules: vec![SplitDnsRule {
                id: "ai".to_string(),
                name: "AI Rule".to_string(),
                enabled: true,
                domains: vec!["gemini.google.com".to_string()],
                primary_resolver_id: "dead-primary".to_string(),
                fallback_resolver_ids: vec!["good-fallback".to_string()],
                block_aaaa: false,
                strip_https_svcb: false,
                builtin: false,
            }],
            default_upstream_id: "good-fallback".to_string(),
            fallback_upstream_ids: vec![],
            bypass_lan: true,
            lan_upstream: None,
            upstream_timeout_ms: 500,
        };

        let proxy = start_split_proxy(cfg).await.unwrap();
        let addr = proxy.listen_addr();
        let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let mut buf = vec![0u8; 4096];

        // 3 distinct queries: queries 1 & 2 open primary breaker, query 3 skips dead primary cleanly
        // yet must still be logged & counted as Failover rather than RuleRouted.
        for (i, host) in [
            "a.gemini.google.com",
            "b.gemini.google.com",
            "c.gemini.google.com",
        ]
        .into_iter()
        .enumerate()
        {
            let q = build_query(0x2000 + i as u16, host, QTYPE_A).unwrap();
            client.send_to(&q, addr).await.unwrap();
            let (n, _) = client.recv_from(&mut buf).await.unwrap();
            let r = parse_response(&buf[..n]).unwrap();
            assert_eq!(r.a_records, vec![Ipv4Addr::new(203, 0, 113, 99)]);
        }

        let stats = proxy.stats();
        assert_eq!(stats.failovers, 3);
        let events = proxy.recent_queries(5);
        assert_eq!(events.len(), 3);
        assert!(events.iter().all(|e| e.action == QueryAction::Failover));

        proxy.stop().await;
        h1.abort();
    }
}
