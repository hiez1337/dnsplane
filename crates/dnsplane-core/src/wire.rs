use std::net::{Ipv4Addr, Ipv6Addr};
use thiserror::Error;

pub const QTYPE_A: u16 = 1;
pub const QTYPE_CNAME: u16 = 5;
pub const QTYPE_AAAA: u16 = 28;
pub const QTYPE_SVCB: u16 = 64;
pub const QTYPE_HTTPS: u16 = 65;
pub const QCLASS_IN: u16 = 1;

pub const RCODE_NOERROR: u8 = 0;
pub const RCODE_SERVFAIL: u8 = 2;
pub const RCODE_NXDOMAIN: u8 = 3;

#[derive(Debug, Error)]
pub enum WireError {
    #[error("DNS packet too short ({0} bytes)")]
    TooShort(usize),
    #[error("invalid domain name: {0}")]
    InvalidName(String),
    #[error("DNS compression pointer loop or out-of-bounds offset")]
    InvalidPointer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsQuestion {
    pub txid: u16,
    pub qname: String,
    pub qtype: u16,
    pub qclass: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedDnsResponse {
    pub txid: u16,
    pub rcode: u8,
    pub a_records: Vec<Ipv4Addr>,
    pub aaaa_records: Vec<Ipv6Addr>,
    pub cname_records: Vec<String>,
    pub min_ttl: u32,
}

pub fn build_query(txid: u16, domain: &str, qtype: u16) -> Result<Vec<u8>, WireError> {
    let clean = domain.trim().trim_end_matches('.');
    if clean.is_empty() || clean.len() > 253 {
        return Err(WireError::InvalidName(domain.to_string()));
    }
    let mut buf = Vec::with_capacity(64);
    buf.extend_from_slice(&txid.to_be_bytes());
    buf.extend_from_slice(&0x0100u16.to_be_bytes()); // standard query, RD=1
    buf.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT = 1
    buf.extend_from_slice(&0u16.to_be_bytes()); // ANCOUNT = 0
    buf.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT = 0
    buf.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT = 0

    for label in clean.split('.') {
        let bytes = label.as_bytes();
        if bytes.is_empty() || bytes.len() > 63 {
            return Err(WireError::InvalidName(domain.to_string()));
        }
        buf.push(bytes.len() as u8);
        buf.extend_from_slice(bytes);
    }
    buf.push(0);
    buf.extend_from_slice(&qtype.to_be_bytes());
    buf.extend_from_slice(&QCLASS_IN.to_be_bytes());
    Ok(buf)
}

pub fn parse_question(pkt: &[u8]) -> Result<DnsQuestion, WireError> {
    if pkt.len() < 12 {
        return Err(WireError::TooShort(pkt.len()));
    }
    let txid = u16::from_be_bytes([pkt[0], pkt[1]]);
    let qdcount = u16::from_be_bytes([pkt[4], pkt[5]]);
    if qdcount == 0 {
        return Err(WireError::InvalidName("empty question section".to_string()));
    }
    let (qname, next) = read_name(pkt, 12)?;
    if next + 4 > pkt.len() {
        return Err(WireError::TooShort(pkt.len()));
    }
    let qtype = u16::from_be_bytes([pkt[next], pkt[next + 1]]);
    let qclass = u16::from_be_bytes([pkt[next + 2], pkt[next + 3]]);
    Ok(DnsQuestion {
        txid,
        qname: qname.to_ascii_lowercase(),
        qtype,
        qclass,
    })
}

pub fn parse_response(pkt: &[u8]) -> Result<ParsedDnsResponse, WireError> {
    if pkt.len() < 12 {
        return Err(WireError::TooShort(pkt.len()));
    }
    let txid = u16::from_be_bytes([pkt[0], pkt[1]]);
    let rcode = pkt[3] & 0x0F;
    let qdcount = u16::from_be_bytes([pkt[4], pkt[5]]);
    let ancount = u16::from_be_bytes([pkt[6], pkt[7]]);

    let mut idx = 12usize;
    for _ in 0..qdcount {
        let (_, next) = read_name(pkt, idx)?;
        idx = next + 4;
        if idx > pkt.len() {
            return Err(WireError::TooShort(pkt.len()));
        }
    }

    let mut a_records = Vec::new();
    let mut aaaa_records = Vec::new();
    let mut cname_records = Vec::new();
    let mut min_ttl = u32::MAX;

    for _ in 0..ancount {
        let (_, next) = read_name(pkt, idx)?;
        if next + 10 > pkt.len() {
            return Err(WireError::TooShort(pkt.len()));
        }
        let rtype = u16::from_be_bytes([pkt[next], pkt[next + 1]]);
        let ttl = u32::from_be_bytes([pkt[next + 4], pkt[next + 5], pkt[next + 6], pkt[next + 7]]);
        let rdlen = u16::from_be_bytes([pkt[next + 8], pkt[next + 9]]) as usize;
        let rdata_start = next + 10;
        let rdata_end = rdata_start + rdlen;
        if rdata_end > pkt.len() {
            return Err(WireError::TooShort(pkt.len()));
        }
        min_ttl = min_ttl.min(ttl);
        match rtype {
            QTYPE_A if rdlen == 4 => {
                a_records.push(Ipv4Addr::new(
                    pkt[rdata_start],
                    pkt[rdata_start + 1],
                    pkt[rdata_start + 2],
                    pkt[rdata_start + 3],
                ));
            }
            QTYPE_AAAA if rdlen == 16 => {
                let mut octets = [0u8; 16];
                octets.copy_from_slice(&pkt[rdata_start..rdata_end]);
                aaaa_records.push(Ipv6Addr::from(octets));
            }
            QTYPE_CNAME => {
                if let Ok((cname, _)) = read_name(pkt, rdata_start) {
                    cname_records.push(cname);
                }
            }
            _ => {}
        }
        idx = rdata_end;
    }

    Ok(ParsedDnsResponse {
        txid,
        rcode,
        a_records,
        aaaa_records,
        cname_records,
        min_ttl: if min_ttl == u32::MAX { 60 } else { min_ttl },
    })
}

/// Build an empty NOERROR (NODATA) or SERVFAIL reply preserving the original question bytes.
pub fn synthesize_empty_reply(query: &[u8], rcode: u8) -> Result<Vec<u8>, WireError> {
    if query.len() < 12 {
        return Err(WireError::TooShort(query.len()));
    }
    if u16::from_be_bytes([query[4], query[5]]) == 0 {
        return Err(WireError::InvalidName("empty question section".to_string()));
    }
    let (_, next) = read_name(query, 12)?;
    let q_end = next + 4;
    if q_end > query.len() {
        return Err(WireError::TooShort(query.len()));
    }
    let mut out = Vec::with_capacity(q_end);
    out.extend_from_slice(&query[0..2]); // preserve TXID
    let rd = query[2] & 0x01;
    out.push(0x80 | rd); // QR=1, Opcode=0, RD preserved
    out.push(0x80 | (rcode & 0x0F)); // RA=1, RCODE
    out.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT=1
    out.extend_from_slice(&0u16.to_be_bytes()); // ANCOUNT=0
    out.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT=0
    out.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT=0
    out.extend_from_slice(&query[12..q_end]);
    Ok(out)
}

pub fn rewrite_txid(packet: &mut [u8], txid: u16) {
    if packet.len() >= 2 {
        let bytes = txid.to_be_bytes();
        packet[0] = bytes[0];
        packet[1] = bytes[1];
    }
}

fn read_name(pkt: &[u8], start: usize) -> Result<(String, usize), WireError> {
    let mut labels = Vec::new();
    let mut idx = start;
    let mut end_pos = None;
    let mut jumps = 0u8;

    loop {
        if idx >= pkt.len() {
            return Err(WireError::InvalidPointer);
        }
        let len = pkt[idx];
        if len == 0 {
            if end_pos.is_none() {
                end_pos = Some(idx + 1);
            }
            break;
        }
        if (len & 0xC0) == 0xC0 {
            if idx + 1 >= pkt.len() {
                return Err(WireError::InvalidPointer);
            }
            let ptr = (((len & 0x3F) as usize) << 8) | (pkt[idx + 1] as usize);
            if ptr >= pkt.len() || jumps >= 16 {
                return Err(WireError::InvalidPointer);
            }
            if end_pos.is_none() {
                end_pos = Some(idx + 2);
            }
            idx = ptr;
            jumps += 1;
            continue;
        }
        if (len & 0xC0) != 0 {
            return Err(WireError::InvalidPointer);
        }
        let l = len as usize;
        let next = idx + 1 + l;
        if next > pkt.len() {
            return Err(WireError::TooShort(pkt.len()));
        }
        let label = String::from_utf8_lossy(&pkt[idx + 1..next]).into_owned();
        labels.push(label);
        idx = next;
    }

    Ok((labels.join("."), end_pos.unwrap_or(idx)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_query_and_nodata_reply() {
        let q = build_query(0x4242, "gemini.google.com", QTYPE_HTTPS).unwrap();
        let parsed = parse_question(&q).unwrap();
        assert_eq!(parsed.txid, 0x4242);
        assert_eq!(parsed.qname, "gemini.google.com");
        assert_eq!(parsed.qtype, QTYPE_HTTPS);

        let reply = synthesize_empty_reply(&q, RCODE_NOERROR).unwrap();
        let resp = parse_response(&reply).unwrap();
        assert_eq!(resp.txid, 0x4242);
        assert_eq!(resp.rcode, RCODE_NOERROR);
        assert!(resp.a_records.is_empty());
        assert!(resp.aaaa_records.is_empty());
    }

    #[test]
    fn parses_compressed_a_and_aaaa_answers() {
        let mut pkt = build_query(0x1234, "example.com", QTYPE_A).unwrap();
        pkt[2] = 0x81;
        pkt[3] = 0x80; // QR=1, RA=1, NOERROR
        pkt[7] = 2; // ANCOUNT=2
        // Answer 1: pointer to offset 12, type A, class IN, ttl 120, 93.184.216.34
        pkt.extend_from_slice(&[0xC0, 0x0C, 0, 1, 0, 1, 0, 0, 0, 120, 0, 4, 93, 184, 216, 34]);
        // Answer 2: pointer to offset 12, type AAAA, class IN, ttl 60, ::1
        pkt.extend_from_slice(&[
            0xC0, 0x0C, 0, 28, 0, 1, 0, 0, 0, 60, 0, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 1,
        ]);
        let parsed = parse_response(&pkt).unwrap();
        assert_eq!(parsed.a_records, vec![Ipv4Addr::new(93, 184, 216, 34)]);
        assert_eq!(parsed.aaaa_records, vec![Ipv6Addr::LOCALHOST]);
        assert_eq!(parsed.min_ttl, 60);
    }

    #[test]
    fn rejects_reserved_label_bits_and_empty_question_reply() {
        for flag in [0x40u8, 0x80u8] {
            let mut pkt = vec![0u8; 18];
            pkt[4..6].copy_from_slice(&1u16.to_be_bytes());
            pkt[12] = flag | 0x03;
            pkt[13..16].copy_from_slice(b"abc");
            pkt[16] = 0;
            assert!(matches!(parse_question(&pkt), Err(WireError::InvalidPointer)));
        }

        let mut empty_q = vec![0u8; 16];
        empty_q[0..2].copy_from_slice(&0x1234u16.to_be_bytes());
        // QDCOUNT = 0
        assert!(matches!(
            synthesize_empty_reply(&empty_q, RCODE_SERVFAIL),
            Err(WireError::InvalidName(_))
        ));
    }
}
