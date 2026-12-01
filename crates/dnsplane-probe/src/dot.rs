use anyhow::{Context, Result, bail};
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_native_tls::TlsConnector;

#[derive(Debug, Clone)]
pub struct DotQueryOutcome {
    pub wire_response: Vec<u8>,
    pub latency_ms: f64,
    pub used_ip: IpAddr,
}

/// Executes an RFC 7858 DNS-over-TLS query over TCP:853 via Windows SChannel (native-tls)
/// with strict SNI & certificate hostname verification.
pub async fn query_dot_raw(
    ip: IpAddr,
    sni_host: &str,
    wire_query: &[u8],
    max_duration: Duration,
) -> Result<DotQueryOutcome> {
    let started = Instant::now();
    let addr = SocketAddr::new(ip, 853);
    let tcp = timeout(max_duration, TcpStream::connect(addr))
        .await
        .context("DoT TCP connect timed out")?
        .with_context(|| format!("DoT TCP connect to {addr} failed"))?;

    let raw_connector = native_tls::TlsConnector::builder()
        .min_protocol_version(Some(native_tls::Protocol::Tlsv12))
        .build()
        .context("failed to build native TLS connector")?;
    let connector = TlsConnector::from(raw_connector);
    let mut tls = timeout(max_duration, connector.connect(sni_host, tcp))
        .await
        .context("DoT TLS handshake timed out")?
        .with_context(|| format!("DoT TLS handshake with {sni_host} ({ip}) failed"))?;

    let len = u16::try_from(wire_query.len()).context("DNS query exceeds u16 length")?;
    let mut frame = Vec::with_capacity(2 + wire_query.len());
    frame.extend_from_slice(&len.to_be_bytes());
    frame.extend_from_slice(wire_query);

    timeout(max_duration, tls.write_all(&frame))
        .await
        .context("DoT write timed out")??;
    timeout(max_duration, tls.flush())
        .await
        .context("DoT flush timed out")??;

    let mut len_buf = [0u8; 2];
    timeout(max_duration, tls.read_exact(&mut len_buf))
        .await
        .context("DoT read length timed out")??;
    let resp_len = u16::from_be_bytes(len_buf) as usize;
    if resp_len < 12 {
        bail!("DoT response too short ({resp_len} bytes)");
    }
    let mut resp = vec![0u8; resp_len];
    timeout(max_duration, tls.read_exact(&mut resp))
        .await
        .context("DoT read body timed out")??;

    Ok(DotQueryOutcome {
        wire_response: resp,
        latency_ms: started.elapsed().as_secs_f64() * 1000.0,
        used_ip: ip,
    })
}
