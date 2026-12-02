use anyhow::{Context, Result, bail};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use url::Url;

const MAX_CACHED_DOH_CLIENTS: usize = 128;

type DohClientMap = HashMap<(String, Option<IpAddr>), reqwest::Client>;

#[derive(Debug, Clone)]
pub struct DohQueryOutcome {
    pub wire_response: Vec<u8>,
    pub latency_ms: f64,
    pub http_version: String,
    pub used_ip: Option<IpAddr>,
}

/// Pooled RFC 8484 DNS-over-HTTPS client that caches `reqwest::Client` instances
/// per `(doh_url, pinned_ip)` so TLS sessions and HTTP/2 streams are reused across queries.
#[derive(Debug, Clone, Default)]
pub struct DohClient {
    clients: Arc<RwLock<DohClientMap>>,
}

impl DohClient {
    pub fn new() -> Self {
        Self::default()
    }

    fn get_or_build_client(
        &self,
        doh_url: &str,
        parsed: &Url,
        pinned_ip: Option<IpAddr>,
    ) -> Result<reqwest::Client> {
        let key = (doh_url.to_string(), pinned_ip);
        if let Some(existing) = self.clients.read().get(&key) {
            return Ok(existing.clone());
        }

        let host = parsed
            .host_str()
            .context("DoH URL missing hostname")?
            .to_string();
        let port = parsed.port_or_known_default().unwrap_or(443);

        let mut builder = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(3))
            .pool_idle_timeout(Duration::from_secs(60))
            .user_agent("DNSPlane/1.0");

        if let Some(ip) = pinned_ip {
            builder = builder.resolve(&host, SocketAddr::new(ip, port));
        }

        let client = builder.build().context("failed to build DoH HTTP client")?;
        let mut guard = self.clients.write();
        if guard.len() >= MAX_CACHED_DOH_CLIENTS {
            guard.clear();
        }
        guard.insert(key, client.clone());
        Ok(client)
    }

    pub async fn query(
        &self,
        doh_url: &str,
        wire_query: &[u8],
        pinned_ip: Option<IpAddr>,
        timeout: Duration,
    ) -> Result<DohQueryOutcome> {
        let parsed = Url::parse(doh_url).with_context(|| format!("invalid DoH URL: {doh_url}"))?;
        let client = self.get_or_build_client(doh_url, &parsed, pinned_ip)?;
        let started = Instant::now();
        let resp = client
            .post(parsed)
            .timeout(timeout)
            .header("content-type", "application/dns-message")
            .header("accept", "application/dns-message")
            .body(wire_query.to_vec())
            .send()
            .await
            .with_context(|| format!("DoH request to {doh_url} failed"))?;

        let status = resp.status().as_u16();
        let version = format!("{:?}", resp.version());
        let body = resp.bytes().await.context("failed to read DoH body")?;
        let latency_ms = started.elapsed().as_secs_f64() * 1000.0;

        if status != 200 {
            bail!("DoH HTTP {status} from {doh_url}");
        }
        if body.len() < 12 {
            bail!(
                "DoH response too short ({} bytes) from {doh_url}",
                body.len()
            );
        }

        Ok(DohQueryOutcome {
            wire_response: body.to_vec(),
            latency_ms,
            http_version: version,
            used_ip: pinned_ip,
        })
    }
}

/// Executes a one-shot RFC 8484 DNS-over-HTTPS POST wire query.
/// Prefer `DohClient` when issuing multiple queries so connections are pooled.
pub async fn query_doh_raw(
    doh_url: &str,
    wire_query: &[u8],
    pinned_ip: Option<IpAddr>,
    timeout: Duration,
) -> Result<DohQueryOutcome> {
    DohClient::new()
        .query(doh_url, wire_query, pinned_ip, timeout)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnsplane_core::wire::{
        QTYPE_A, RCODE_NOERROR, build_query, parse_response, synthesize_empty_reply,
    };
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn query_doh_raw_validates_http_response_on_local_mock() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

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

        let q = build_query(0x7777, "example.com", QTYPE_A).unwrap();
        let url = format!("http://127.0.0.1:{}/dns-query", addr.port());
        let outcome = query_doh_raw(&url, &q, None, Duration::from_secs(2))
            .await
            .unwrap();
        let parsed = parse_response(&outcome.wire_response).unwrap();
        assert_eq!(parsed.txid, 0x7777);
        assert_eq!(parsed.rcode, RCODE_NOERROR);
        server.await.unwrap();
    }
}
