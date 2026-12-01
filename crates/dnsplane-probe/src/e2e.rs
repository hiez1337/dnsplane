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
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepProbeReport {
    pub resolver_id: String,
    pub resolver_name: String,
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
            ips.into_iter().take(3).map(Some).collect()
        }
    } else {
        vec![None]
    }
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

    let mut last_err = None;
    let mut last_ip = None;
    let per_try_timeout = if candidate_ips.len() > 1 {
        timeout.min(Duration::from_secs(2))
    } else {
        timeout
    };

    for pinned_ip in candidate_ips {
        last_ip = pinned_ip;
        match query_doh_raw(&resolver.doh_url, &wire_q, pinned_ip, per_try_timeout).await {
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
                    return AvailabilityEntry {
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
                    };
                }
                Err(e) => {
                    last_err = Some(e.to_string());
                }
            },
            Err(e) => {
                last_err = Some(e.to_string());
            }
        }
    }

    AvailabilityEntry {
        resolver_id: resolver.id.clone(),
        status: ResolverStatus::Offline,
        latency_ms: None,
        http_version: None,
        resolved_ips: vec![],
        bootstrap_ip: last_ip.map(|i| i.to_string()),
        error: last_err,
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

    let mut handles = Vec::with_capacity(target_list.len());
    for dom in target_list {
        let doh_url = resolver.doh_url.clone();
        let excl = Arc::clone(&excluded);
        let cands = Arc::clone(&candidate_ips);
        handles.push(tokio::spawn(async move {
            probe_domain_e2e(&doh_url, &cands, &dom, &excl, timeout).await
        }));
    }

    let mut results = Vec::with_capacity(handles.len());
    for h in handles {
        if let Ok(r) = h.await {
            results.push(r);
        }
    }

    let ok_count = results.iter().filter(|d| d.verdict == DomainVerdict::Ok).count();
    let total_count = results.len();

    DeepProbeReport {
        resolver_id: resolver.id.clone(),
        resolver_name: resolver.name.clone(),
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
                detail: Some(e.to_string()),
            };
        }
    };
    let q_aaaa = build_query(0x2222, domain, QTYPE_AAAA).ok();

    let per_try_timeout = if candidate_doh_ips.len() > 1 {
        timeout.min(Duration::from_secs(2))
    } else {
        timeout
    };

    let mut a_res: Option<Result<crate::doh::DohQueryOutcome, anyhow::Error>> = None;
    let mut used_doh_ip: Option<IpAddr> = None;
    for &cand_ip in candidate_doh_ips {
        match query_doh_raw(doh_url, &q_a, cand_ip, per_try_timeout).await {
            Ok(outcome) => {
                used_doh_ip = outcome.used_ip;
                a_res = Some(Ok(outcome));
                break;
            }
            Err(e) => {
                a_res = Some(Err(e));
            }
        }
    }

    let a_res = a_res.unwrap_or_else(|| Err(anyhow::anyhow!("no candidate DoH endpoints")));
    let aaaa_ips: Vec<String> = match (a_res.is_ok(), q_aaaa) {
        (true, Some(qa)) => match query_doh_raw(doh_url, &qa, used_doh_ip, per_try_timeout).await {
            Ok(o) => parse_response(&o.wire_response)
                .map(|p| p.aaaa_records.into_iter().map(|ip| ip.to_string()).collect())
                .unwrap_or_default(),
            Err(_) => vec![],
        },
        _ => vec![],
    };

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
            detail: Some("Sinkhole or excluded IP returned".to_string()),
        };
    }

    // Try direct-IP strict WebPKI TLS + HTTPS HEAD across up to 2 returned IPv4s.
    let mut last_err = String::new();
    let mut last_is_timeout = false;
    for target_ip in ipv4s.iter().take(2) {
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
}
