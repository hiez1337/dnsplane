use crate::bootstrap::BootstrapResolver;
use crate::doh::query_doh_raw;
use chrono::{DateTime, Utc};
use dnsplane_core::catalog::excluded_sinkhole_ips;
use dnsplane_core::model::{ResolverCategory, ResolverProfile, TrustTier};
use dnsplane_core::wire::{QTYPE_A, QTYPE_AAAA, RCODE_NOERROR, build_query, parse_response};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use url::Url;

pub const DEFAULT_E2E_DOMAINS: &[&str] = &[
    "antigravity.google",
    "cloudcode-pa.googleapis.com",
    "gemini.google.com",
    "aistudio.google.com",
    "chatgpt.com",
    "api.openai.com",
    "claude.ai",
    "github.com",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ProbeGoal {
    #[default]
    Auto,
    AiAccess,
    Speed,
    Privacy,
    Adblock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResolverStatus {
    Online,
    Degraded,
    Offline,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailabilityEntry {
    pub resolver_id: String,
    pub status: ResolverStatus,
    pub latency_ms: Option<f64>,
    pub http_version: Option<String>,
    pub resolved_ips: Vec<String>,
    pub bootstrap_ip: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailabilityMatrix {
    pub checked_at: DateTime<Utc>,
    pub duration_ms: u64,
    pub vpn_active: bool,
    pub goal: ProbeGoal,
    pub recommended_ids: Vec<String>,
    pub results: Vec<AvailabilityEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DomainVerdict {
    Ok,
    GeoBlocked403,
    Sinkholed,
    CertMismatch,
    TlsReset,
    DnsFailed,
    Timeout,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepDomainResult {
    pub domain: String,
    pub verdict: DomainVerdict,
    pub dns_ms: Option<f64>,
    pub tls_https_ms: Option<f64>,
    pub http_status: Option<u16>,
    pub resolved_ipv4: Vec<String>,
    pub resolved_ipv6: Vec<String>,
    #[serde(default)]
    pub doh_server_ip: Option<String>,
    #[serde(default)]
    pub connected_ip: Option<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepProbeReport {
    pub resolver_id: String,
    pub resolver_name: String,
    #[serde(default)]
    pub doh_url: String,
    #[serde(default)]
    pub doh_server_ip: Option<String>,
    pub checked_at: DateTime<Utc>,
    pub duration_ms: u64,
    pub ok_count: usize,
    pub total_count: usize,
    pub domains: Vec<DeepDomainResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptivePortalStatus {
    pub detected: bool,
    pub online: bool,
    pub redirect_url: Option<String>,
    pub detail: String,
}

pub fn answer_sinkhole_ips() -> HashSet<String> {
    excluded_sinkhole_ips()
        .into_iter()
        .filter(|e| e.label != "GeoHide Relay")
        .map(|e| e.ip)
        .collect()
}

pub async fn resolve_candidate_doh_ips(
    resolver: &ResolverProfile,
    bootstrap: &BootstrapResolver,
) -> Vec<Option<IpAddr>> {
    let host = Url::parse(&resolver.doh_url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string));

    if let Some(ref h) = host {
        let mut ips: Vec<IpAddr> = if resolver.dynamic_bootstrap {
            bootstrap
                .resolve_host(h, &resolver.ipv4)
                .await
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        for raw in &resolver.ipv4 {
            if let Ok(ip) = raw.parse::<IpAddr>()
                && !ips.contains(&ip)
            {
                ips.push(ip);
            }
        }
        if ips.is_empty() {
            vec![None]
        } else {
            ips.into_iter().take(8).map(Some).collect()
        }
    } else {
        vec![None]
    }
}

/// Queries candidate pinned DoH IPs concurrently, returning the first valid RFC 8484 reply
/// and aborting remaining in-flight attempts. Keeps multi-IP pools (e.g. GeoHide 7 IPs,
/// DNSForge 4 IPs) fast without silently truncating candidates beyond the first 3.
async fn query_doh_candidates(
    doh_url: &str,
    wire_query: &[u8],
    candidate_ips: &[Option<IpAddr>],
    timeout: Duration,
) -> anyhow::Result<crate::doh::DohQueryOutcome> {
    if candidate_ips.is_empty() {
        anyhow::bail!("no candidate DoH endpoints");
    }
    if candidate_ips.len() == 1 {
        return query_doh_raw(doh_url, wire_query, candidate_ips[0], timeout).await;
    }

    let mut set = tokio::task::JoinSet::new();
    for &cand_ip in candidate_ips {
        let url = doh_url.to_string();
        let q = wire_query.to_vec();
        set.spawn(async move { query_doh_raw(&url, &q, cand_ip, timeout).await });
    }

    let mut last_err: Option<anyhow::Error> = None;
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(Ok(outcome)) => {
                set.abort_all();
                return Ok(outcome);
            }
            Ok(Err(e)) => {
                last_err = Some(e);
            }
            Err(e) => {
                last_err = Some(anyhow::anyhow!(e));
            }
        }
    }

    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("all candidate DoH endpoints failed")))
}

pub async fn run_availability_matrix(
    resolvers: &[ResolverProfile],
    vpn_active: bool,
    goal: ProbeGoal,
    timeout_secs: u64,
) -> AvailabilityMatrix {
    let started = Instant::now();
    let bootstrap = Arc::new(BootstrapResolver::new());
    let sem = Arc::new(Semaphore::new(12));
    let timeout = Duration::from_secs(timeout_secs.clamp(2, 10));
    let excluded: Arc<HashSet<String>> = Arc::new(answer_sinkhole_ips());

    let mut handles = Vec::with_capacity(resolvers.len());
    for r in resolvers {
        let r = r.clone();
        let bs = Arc::clone(&bootstrap);
        let sem = Arc::clone(&sem);
        let excl = Arc::clone(&excluded);
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok();
            probe_single_availability(&r, &bs, &excl, timeout).await
        }));
    }

    let mut results = Vec::with_capacity(handles.len());
    for h in handles {
        if let Ok(entry) = h.await {
            results.push(entry);
        }
    }

    let recommended_ids = compute_recommendations(resolvers, &results, vpn_active, goal);

    AvailabilityMatrix {
        checked_at: Utc::now(),
        duration_ms: started.elapsed().as_millis() as u64,
        vpn_active,
        goal,
        recommended_ids,
        results,
    }
}

async fn probe_single_availability(
    resolver: &ResolverProfile,
    bootstrap: &BootstrapResolver,
    excluded: &HashSet<String>,
    timeout: Duration,
) -> AvailabilityEntry {
    let candidate_ips = resolve_candidate_doh_ips(resolver, bootstrap).await;

    let test_domain = if resolver.category == ResolverCategory::AiAccess {
        "gemini.google.com"
    } else {
        "cloudflare.com"
    };

    let wire_q = match build_query(0x5A11, test_domain, QTYPE_A) {
        Ok(q) => q,
        Err(e) => {
            return AvailabilityEntry {
                resolver_id: resolver.id.clone(),
                status: ResolverStatus::Offline,
                latency_ms: None,
                http_version: None,
                resolved_ips: vec![],
                bootstrap_ip: candidate_ips.first().copied().flatten().map(|i| i.to_string()),
                error: Some(e.to_string()),
            };
        }
    };

    match query_doh_candidates(&resolver.doh_url, &wire_q, &candidate_ips, timeout).await {
        Ok(outcome) => match parse_response(&outcome.wire_response) {
            Ok(parsed) => {
                let ips: Vec<String> = parsed.a_records.iter().map(|ip| ip.to_string()).collect();
                let sinkholed = ips.iter().any(|ip| ip == "0.0.0.0" || excluded.contains(ip));
                let status = if parsed.rcode == RCODE_NOERROR && !ips.is_empty() && !sinkholed {
                    ResolverStatus::Online
                } else if parsed.rcode == RCODE_NOERROR {
                    ResolverStatus::Degraded
                } else {
                    ResolverStatus::Offline
                };
                AvailabilityEntry {
                    resolver_id: resolver.id.clone(),
                    status,
                    latency_ms: Some((outcome.latency_ms * 10.0).round() / 10.0),
                    http_version: Some(outcome.http_version),
                    resolved_ips: ips,
                    bootstrap_ip: outcome.used_ip.map(|i| i.to_string()),
                    error: if sinkholed {
                        Some("Sinkholed or excluded IP returned".to_string())
                    } else {
                        None
                    },
                }
            }
            Err(e) => AvailabilityEntry {
                resolver_id: resolver.id.clone(),
                status: ResolverStatus::Offline,
                latency_ms: None,
                http_version: None,
                resolved_ips: vec![],
                bootstrap_ip: outcome.used_ip.map(|i| i.to_string()),
                error: Some(e.to_string()),
            },
        },
        Err(e) => AvailabilityEntry {
            resolver_id: resolver.id.clone(),
            status: ResolverStatus::Offline,
            latency_ms: None,
            http_version: None,
            resolved_ips: vec![],
            bootstrap_ip: None,
            error: Some(e.to_string()),
        },
    }
}

fn compute_recommendations(
    resolvers: &[ResolverProfile],
    results: &[AvailabilityEntry],
    vpn_active: bool,
    goal: ProbeGoal,
) -> Vec<String> {
    let mut scored: Vec<(i32, f64, String)> = Vec::new();
    for entry in results {
        if entry.status != ResolverStatus::Online {
            continue;
        }
        let Some(prof) = resolvers.iter().find(|r| r.id == entry.resolver_id) else {
            continue;
        };
        let rtt = entry.latency_ms.unwrap_or(9999.0);
        let priority = match goal {
            ProbeGoal::AiAccess => match prof.category {
                ResolverCategory::AiAccess => 0,
                ResolverCategory::Speed => 1,
                _ => 2,
            },
            ProbeGoal::Speed => match prof.category {
                ResolverCategory::Speed => 0,
                ResolverCategory::Privacy => 1,
                ResolverCategory::Domestic => 1,
                _ => 2,
            },
            ProbeGoal::Privacy => match prof.category {
                ResolverCategory::Privacy => 0,
                ResolverCategory::Speed if prof.trust_tier == TrustTier::CleanPublic => 1,
                _ => 2,
            },
            ProbeGoal::Adblock => match prof.category {
                ResolverCategory::Adblock => 0,
                ResolverCategory::Privacy => 1,
                _ => 2,
            },
            ProbeGoal::Auto => {
                if vpn_active {
                    match prof.category {
                        ResolverCategory::Speed | ResolverCategory::Privacy => 0,
                        ResolverCategory::Adblock => 1,
                        _ => 2,
                    }
                } else {
                    match prof.category {
                        ResolverCategory::AiAccess => 0,
                        ResolverCategory::Domestic => 1,
                        ResolverCategory::Speed => 2,
                        _ => 3,
                    }
                }
            }
        };
        scored.push((priority, rtt, prof.id.clone()));
    }
    scored.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    scored.into_iter().take(3).map(|(_, _, id)| id).collect()
}

/// Deep end-to-end verification: DNS resolution -> sinkhole check -> strict WebPKI TLS + HTTPS status.
pub async fn run_deep_probe(
    resolver: &ResolverProfile,
    domains: &[String],
    timeout_secs: u64,
) -> DeepProbeReport {
    let started = Instant::now();
    let bootstrap = Arc::new(BootstrapResolver::new());
    let timeout = Duration::from_secs(timeout_secs.clamp(2, 10));
    let excluded: Arc<HashSet<String>> = Arc::new(answer_sinkhole_ips());

    let candidate_ips = Arc::new(resolve_candidate_doh_ips(resolver, &bootstrap).await);

    let target_list: Vec<String> = if domains.is_empty() {
        DEFAULT_E2E_DOMAINS.iter().map(|s| (*s).to_string()).collect()
    } else {
        domains.to_vec()
    };

    let mut results = Vec::with_capacity(target_list.len());
    let mut preferred_doh_ip: Option<IpAddr> = None;

    // For multi-IP pools, probe the first domain first so we discover a live DoH node once
    // and reuse it as the primary candidate for the remaining domains without N×M amplification.
    let remaining_domains = if candidate_ips.len() > 1 && target_list.len() > 1 {
        let first_res = probe_domain_e2e(
            &resolver.doh_url,
            None,
            &candidate_ips,
            &target_list[0],
            &excluded,
            timeout,
        )
        .await;
        preferred_doh_ip = first_res
            .doh_server_ip
            .as_deref()
            .and_then(|s| s.parse::<IpAddr>().ok());
        results.push(first_res);
        &target_list[1..]
    } else {
        &target_list[..]
    };

    let mut handles = Vec::with_capacity(remaining_domains.len());
    for dom in remaining_domains {
        let dom = dom.clone();
        let doh_url = resolver.doh_url.clone();
        let excl = Arc::clone(&excluded);
        let cands = Arc::clone(&candidate_ips);
        handles.push(tokio::spawn(async move {
            probe_domain_e2e(&doh_url, preferred_doh_ip, &cands, &dom, &excl, timeout).await
        }));
    }

    for h in handles {
        if let Ok(r) = h.await {
            results.push(r);
        }
    }

    let ok_count = results.iter().filter(|d| d.verdict == DomainVerdict::Ok).count();
    let total_count = results.len();
    let doh_server_ip = results.iter().find_map(|d| d.doh_server_ip.clone());

    DeepProbeReport {
        resolver_id: resolver.id.clone(),
        resolver_name: resolver.name.clone(),
        doh_url: resolver.doh_url.clone(),
        doh_server_ip,
        checked_at: Utc::now(),
        duration_ms: started.elapsed().as_millis() as u64,
        ok_count,
        total_count,
        domains: results,
    }
}

fn format_error_chain(err: &(dyn std::error::Error + 'static)) -> String {
    let mut parts = vec![err.to_string()];
    let mut cur = err.source();
    while let Some(src) = cur {
        parts.push(src.to_string());
        cur = src.source();
    }
    parts.join(": ")
}

fn classify_tls_error_str(is_timeout: bool, err_chain: &str) -> DomainVerdict {
    let low = err_chain.to_ascii_lowercase();
    if is_timeout || low.contains("timed out") || low.contains("timeout") {
        DomainVerdict::Timeout
    } else if low.contains("certificate")
        || low.contains("invalidpeer")
        || low.contains("cert")
        || low.contains("unknown issuer")
        || low.contains("self signed")
        || low.contains("untrusted")
        || low.contains("name mismatch")
        || low.contains("wrong host")
        || low.contains("0x800b01")
    {
        DomainVerdict::CertMismatch
    } else {
        DomainVerdict::TlsReset
    }
}

async fn probe_domain_e2e(
    doh_url: &str,
    preferred_doh_ip: Option<IpAddr>,
    candidate_doh_ips: &[Option<IpAddr>],
    domain: &str,
    excluded: &HashSet<String>,
    timeout: Duration,
) -> DeepDomainResult {
    let q_a = match build_query(0x1111, domain, QTYPE_A) {
        Ok(q) => q,
        Err(e) => {
            return DeepDomainResult {
                domain: domain.to_string(),
                verdict: DomainVerdict::DnsFailed,
                dns_ms: None,
                tls_https_ms: None,
                http_status: None,
                resolved_ipv4: vec![],
                resolved_ipv6: vec![],
                doh_server_ip: None,
                connected_ip: None,
                detail: Some(e.to_string()),
            };
        }
    };
    let q_aaaa = build_query(0x2222, domain, QTYPE_AAAA).ok();

    let per_try_timeout = if candidate_doh_ips.len() > 1 {
        timeout.min(Duration::from_secs(3))
    } else {
        timeout
    };

    let a_res = if let Some(pref) = preferred_doh_ip {
        match query_doh_raw(doh_url, &q_a, Some(pref), per_try_timeout).await {
            Ok(outcome) => Ok(outcome),
            Err(first_err) => {
                let others: Vec<Option<IpAddr>> = candidate_doh_ips
                    .iter()
                    .copied()
                    .filter(|c| *c != Some(pref))
                    .collect();
                if others.is_empty() {
                    Err(first_err)
                } else {
                    query_doh_candidates(doh_url, &q_a, &others, per_try_timeout).await
                }
            }
        }
    } else {
        query_doh_candidates(doh_url, &q_a, candidate_doh_ips, per_try_timeout).await
    };

    let used_doh_ip: Option<IpAddr> = a_res.as_ref().ok().and_then(|o| o.used_ip);
    let aaaa_ips: Vec<String> = match (a_res.is_ok(), q_aaaa) {
        (true, Some(qa)) => match query_doh_raw(doh_url, &qa, used_doh_ip, per_try_timeout).await {
            Ok(o) => parse_response(&o.wire_response)
                .map(|p| p.aaaa_records.into_iter().map(|ip| ip.to_string()).collect())
                .unwrap_or_default(),
            Err(_) => vec![],
        },
        _ => vec![],
    };

    let used_doh_ip_str = used_doh_ip.map(|ip| ip.to_string());

    let (dns_ms, ipv4s) = match a_res {
        Ok(out) => match parse_response(&out.wire_response) {
            Ok(parsed) if parsed.rcode == RCODE_NOERROR && !parsed.a_records.is_empty() => (
                Some((out.latency_ms * 10.0).round() / 10.0),
                parsed.a_records,
            ),
            Ok(parsed) => {
                return DeepDomainResult {
                    domain: domain.to_string(),
                    verdict: DomainVerdict::DnsFailed,
                    dns_ms: Some((out.latency_ms * 10.0).round() / 10.0),
                    tls_https_ms: None,
                    http_status: None,
                    resolved_ipv4: vec![],
                    resolved_ipv6: aaaa_ips,
                    doh_server_ip: used_doh_ip_str,
                    connected_ip: None,
                    detail: Some(format!("RCODE={} with 0 A records", parsed.rcode)),
                };
            }
            Err(e) => {
                return DeepDomainResult {
                    domain: domain.to_string(),
                    verdict: DomainVerdict::DnsFailed,
                    dns_ms: Some((out.latency_ms * 10.0).round() / 10.0),
                    tls_https_ms: None,
                    http_status: None,
                    resolved_ipv4: vec![],
                    resolved_ipv6: aaaa_ips,
                    doh_server_ip: used_doh_ip_str,
                    connected_ip: None,
                    detail: Some(e.to_string()),
                };
            }
        },
        Err(e) => {
            return DeepDomainResult {
                domain: domain.to_string(),
                verdict: DomainVerdict::DnsFailed,
                dns_ms: None,
                tls_https_ms: None,
                http_status: None,
                resolved_ipv4: vec![],
                resolved_ipv6: aaaa_ips,
                doh_server_ip: used_doh_ip_str,
                connected_ip: None,
                detail: Some(e.to_string()),
            };
        }
    };

    let ipv4_strings: Vec<String> = ipv4s.iter().map(|ip| ip.to_string()).collect();
    if ipv4s
        .iter()
        .any(|ip| *ip == Ipv4Addr::UNSPECIFIED || ip.is_loopback() || excluded.contains(&ip.to_string()))
    {
        return DeepDomainResult {
            domain: domain.to_string(),
            verdict: DomainVerdict::Sinkholed,
            dns_ms,
            tls_https_ms: None,
            http_status: None,
            resolved_ipv4: ipv4_strings,
            resolved_ipv6: aaaa_ips,
            doh_server_ip: used_doh_ip_str,
            connected_ip: None,
            detail: Some("Sinkhole or excluded IP returned".to_string()),
        };
    }

    // Try direct-IP strict WebPKI TLS + HTTPS HEAD across up to 2 returned IPv4s.
    let mut last_err = String::new();
    let mut last_is_timeout = false;
    let mut last_target_ip: Option<String> = None;
    for target_ip in ipv4s.iter().take(2) {
        last_target_ip = Some(target_ip.to_string());
        let client = match reqwest::Client::builder()
            .resolve(domain, SocketAddr::new(IpAddr::V4(*target_ip), 443))
            .connect_timeout(timeout.min(Duration::from_secs(3)))
            .timeout(timeout)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("DNSPlane-Probe/1.0")
            .build()
        {
            Ok(c) => c,
            Err(e) => {
                last_is_timeout = e.is_timeout();
                last_err = format_error_chain(&e);
                continue;
            }
        };

        let t0 = Instant::now();
        let url = format!("https://{domain}/");
        match client.head(&url).send().await {
            Ok(resp) => {
                let elapsed = (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
                let code = resp.status().as_u16();
                let verdict = if code == 403 && matches!(domain, "chatgpt.com" | "claude.ai" | "gemini.google.com") {
                    DomainVerdict::GeoBlocked403
                } else {
                    DomainVerdict::Ok
                };
                return DeepDomainResult {
                    domain: domain.to_string(),
                    verdict,
                    dns_ms,
                    tls_https_ms: Some(elapsed),
                    http_status: Some(code),
                    resolved_ipv4: ipv4_strings,
                    resolved_ipv6: aaaa_ips,
                    doh_server_ip: used_doh_ip_str,
                    connected_ip: Some(target_ip.to_string()),
                    detail: Some(format!("TLS valid -> HTTP {code} via {target_ip}")),
                };
            }
            Err(e) => {
                last_is_timeout = e.is_timeout();
                last_err = format_error_chain(&e);
            }
        }
    }

    let verdict = classify_tls_error_str(last_is_timeout, &last_err);

    DeepDomainResult {
        domain: domain.to_string(),
        verdict,
        dns_ms,
        tls_https_ms: None,
        http_status: None,
        resolved_ipv4: ipv4_strings,
        resolved_ipv6: aaaa_ips,
        doh_server_ip: used_doh_ip_str,
        connected_ip: last_target_ip,
        detail: Some(last_err),
    }
}

pub async fn check_captive_portal() -> CaptivePortalStatus {
    let client = match reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(3))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return CaptivePortalStatus {
                detected: false,
                online: false,
                redirect_url: None,
                detail: e.to_string(),
            };
        }
    };

    match client
        .get("http://www.msftconnecttest.com/connecttest.txt")
        .send()
        .await
    {
        Ok(resp) => {
            let status = resp.status().as_u16();
            if (300..400).contains(&status) {
                let loc = resp
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_string);
                return CaptivePortalStatus {
                    detected: true,
                    online: true,
                    redirect_url: loc,
                    detail: format!("HTTP {status} redirect detected (Captive Portal)"),
                };
            }
            let body = resp.text().await.unwrap_or_default();
            if status == 200 && body.trim() == "Microsoft Connect Test" {
                CaptivePortalStatus {
                    detected: false,
                    online: true,
                    redirect_url: None,
                    detail: "Direct internet connectivity confirmed".to_string(),
                }
            } else {
                CaptivePortalStatus {
                    detected: true,
                    online: true,
                    redirect_url: None,
                    detail: format!("Unexpected NCSI response (HTTP {status})"),
                }
            }
        }
        Err(e) => CaptivePortalStatus {
            detected: false,
            online: false,
            redirect_url: None,
            detail: e.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answer_sinkhole_ips_excludes_geohide_relay_target_ip() {
        let ips = answer_sinkhole_ips();
        assert!(ips.contains("0.0.0.0"));
        assert!(ips.contains("111.88.96.54"));
        assert!(!ips.contains("159.194.200.33"));
    }

    #[test]
    fn classifies_tls_error_chains_accurately() {
        assert_eq!(
            classify_tls_error_str(false, "error sending request: The certificate's CN name does not match (0x800b010f)"),
            DomainVerdict::CertMismatch
        );
        assert_eq!(
            classify_tls_error_str(false, "schannel: SEC_E_UNTRUSTED_ROOT unknown issuer"),
            DomainVerdict::CertMismatch
        );
        assert_eq!(
            classify_tls_error_str(true, "client error (Connect): connection error"),
            DomainVerdict::Timeout
        );
        assert_eq!(
            classify_tls_error_str(false, "operation timed out"),
            DomainVerdict::Timeout
        );
        assert_eq!(
            classify_tls_error_str(false, "connection reset by peer"),
            DomainVerdict::TlsReset
        );
    }

    #[test]
    fn deep_probe_report_deserializes_with_optional_trace_fields_omitted() {
        let legacy_json = r#"{
            "resolverId": "cloudflare",
            "resolverName": "Cloudflare 1.1.1.1",
            "checkedAt": "2026-12-01T12:00:00Z",
            "durationMs": 200,
            "okCount": 1,
            "totalCount": 1,
            "domains": [{
                "domain": "github.com",
                "verdict": "ok",
                "dnsMs": 12.0,
                "tlsHttpsMs": 45.0,
                "httpStatus": 200,
                "resolvedIpv4": ["140.82.121.4"],
                "resolvedIpv6": [],
                "detail": "TLS valid -> HTTP 200 via 140.82.121.4"
            }]
        }"#;
        let parsed: DeepProbeReport = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(parsed.doh_url, "");
        assert_eq!(parsed.doh_server_ip, None);
        assert_eq!(parsed.domains[0].doh_server_ip, None);
        assert_eq!(parsed.domains[0].connected_ip, None);
    }

    #[tokio::test]
    async fn resolve_candidate_doh_ips_preserves_full_multi_ip_pools() {
        let mut prof = dnsplane_core::catalog::builtin_catalog()
            .resolvers
            .into_iter()
            .find(|r| r.id == "geohide")
            .unwrap();
        prof.dynamic_bootstrap = false;
        let bs = BootstrapResolver::new();
        let cands = resolve_candidate_doh_ips(&prof, &bs).await;
        assert_eq!(cands.len(), 7, "all 7 GeoHide IPv4s must be preserved");

        let dnsforge = dnsplane_core::catalog::builtin_catalog()
            .resolvers
            .into_iter()
            .find(|r| r.id == "dnsforge")
            .unwrap();
        let df_cands = resolve_candidate_doh_ips(&dnsforge, &bs).await;
        assert_eq!(df_cands.len(), 4, "all 4 DNSForge IPv4s must be preserved");
    }

    #[tokio::test]
    async fn query_doh_candidates_finds_live_ip_past_first_three_dead_candidates() {
        use dnsplane_core::wire::synthesize_empty_reply;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let n = sock.read(&mut buf).await.unwrap();
            let req = &buf[..n];
            let body_start = req.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let q = &req[body_start..];
            let reply = synthesize_empty_reply(q, RCODE_NOERROR).unwrap();
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                reply.len()
            );
            sock.write_all(header.as_bytes()).await.unwrap();
            sock.write_all(&reply).await.unwrap();
        });

        let q = build_query(0x4321, "example.com", QTYPE_A).unwrap();
        let url = format!("http://doh.local:{port}/dns-query");
        // First 3 IPs are dead loopback addresses on unused/refused routes; 4th is the live mock.
        let candidates = vec![
            Some(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 2))),
            Some(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 3))),
            Some(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 4))),
            Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        ];
        let outcome = query_doh_candidates(&url, &q, &candidates, Duration::from_secs(2))
            .await
            .unwrap();
        assert_eq!(outcome.used_ip, Some(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn run_deep_probe_omits_doh_server_ip_when_all_doh_attempts_fail() {
        let prof = ResolverProfile {
            id: "dead-doh".to_string(),
            name: "Dead DoH".to_string(),
            provider: "Test".to_string(),
            icon_id: "custom".to_string(),
            category: ResolverCategory::Custom,
            ipv4: vec!["127.0.0.1".to_string()],
            ipv6: vec![],
            doh_url: "http://127.0.0.1:1/dns-query".to_string(),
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
        };
        let report = run_deep_probe(&prof, &["example.com".to_string()], 2).await;
        assert_eq!(report.ok_count, 0);
        assert_eq!(report.total_count, 1);
        assert_eq!(report.doh_server_ip, None);
        assert_eq!(report.domains[0].verdict, DomainVerdict::DnsFailed);
        assert_eq!(report.domains[0].doh_server_ip, None);
    }
}
