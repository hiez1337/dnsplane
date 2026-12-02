use anyhow::{Context, Result, bail};
use dnsplane_core::wire::{QTYPE_A, build_query, parse_response};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

const BOOTSTRAP_UPSTREAMS: &[(&str, Ipv4Addr, &str)] = &[
    (
        "cloudflare-dns.com",
        Ipv4Addr::new(1, 1, 1, 1),
        "https://cloudflare-dns.com/dns-query",
    ),
    (
        "dns.google",
        Ipv4Addr::new(8, 8, 8, 8),
        "https://dns.google/dns-query",
    ),
    (
        "common.dot.dns.yandex.net",
        Ipv4Addr::new(77, 88, 8, 1),
        "https://common.dot.dns.yandex.net/dns-query",
    ),
];

#[derive(Debug, Clone)]
struct CacheEntry {
    ips: Vec<IpAddr>,
    expires_at: Instant,
}

/// Resolves DoH/DoT hostnames strictly via pinned clean bootstrap DoH IPs (never system DNS),
/// eliminating recursion loops when local Split-DNS proxy is active and surviving rotating Smart-DNS pools.
#[derive(Debug, Clone, Default)]
pub struct BootstrapResolver {
    cache: Arc<RwLock<HashMap<String, CacheEntry>>>,
}

impl BootstrapResolver {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn resolve_host(&self, host: &str, fallback_ips: &[String]) -> Result<Vec<IpAddr>> {
        let key = host.trim().to_ascii_lowercase();
        if let Ok(ip) = key.parse::<IpAddr>() {
            return Ok(vec![ip]);
        }

        if let Some(cached) = self.cache.read().get(&key)
            && cached.expires_at > Instant::now()
            && !cached.ips.is_empty()
        {
            return Ok(cached.ips.clone());
        }

        // Try pinned clean bootstrap DoH upstreams in sequence (first healthy wins).
        let query = build_query(0xB007, &key, QTYPE_A).context("invalid bootstrap hostname")?;
        for &(bs_host, bs_ip, bs_url) in BOOTSTRAP_UPSTREAMS {
            if bs_host.eq_ignore_ascii_case(&key) {
                return Ok(vec![IpAddr::V4(bs_ip)]);
            }
            let client = match reqwest::Client::builder()
                .no_proxy()
                .resolve(bs_host, SocketAddr::new(IpAddr::V4(bs_ip), 443))
                .connect_timeout(Duration::from_millis(1800))
                .timeout(Duration::from_millis(2500))
                .build()
            {
                Ok(c) => c,
                Err(_) => continue,
            };

            let resp = match client
                .post(bs_url)
                .header("content-type", "application/dns-message")
                .header("accept", "application/dns-message")
                .body(query.clone())
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r,
                _ => continue,
            };

            if let Ok(bytes) = resp.bytes().await
                && let Ok(parsed) = parse_response(&bytes)
                && !parsed.a_records.is_empty()
            {
                let ips: Vec<IpAddr> = parsed.a_records.into_iter().map(IpAddr::V4).collect();
                let ttl = parsed.min_ttl.clamp(60, 1800) as u64;
                self.cache.write().insert(
                    key,
                    CacheEntry {
                        ips: ips.clone(),
                        expires_at: Instant::now() + Duration::from_secs(ttl),
                    },
                );
                return Ok(ips);
            }
        }

        // Fallback to static profile IPs if bootstrap networks are temporarily unreachable.
        let parsed_fallback: Vec<IpAddr> = fallback_ips
            .iter()
            .filter_map(|s| s.parse::<IpAddr>().ok())
            .collect();
        if !parsed_fallback.is_empty() {
            return Ok(parsed_fallback);
        }

        bail!("failed to bootstrap-resolve host '{host}'")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn direct_ip_and_known_bootstrap_host_short_circuit() {
        let bs = BootstrapResolver::new();
        let ip = bs.resolve_host("1.1.1.1", &[]).await.unwrap();
        assert_eq!(ip, vec![IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1))]);

        let cf = bs.resolve_host("cloudflare-dns.com", &[]).await.unwrap();
        assert_eq!(cf, vec![IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1))]);
    }
}
