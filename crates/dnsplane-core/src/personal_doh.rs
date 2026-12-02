use crate::model::{ResolverCategory, ResolverProfile, TrustTier};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::net::Ipv4Addr;
use thiserror::Error;
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PersonalProvider {
    #[serde(rename = "nextdns", alias = "next-dns")]
    NextDns,
    #[serde(rename = "adguard-private", alias = "ad-guard-private")]
    AdGuardPrivate,
    #[serde(rename = "controld-custom", alias = "control-d")]
    ControlD,
    #[serde(rename = "generic", alias = "generic-custom")]
    GenericCustom,
}

#[derive(Debug, Error)]
pub enum PersonalDohError {
    #[error("profile identifier is empty or contains invalid characters")]
    InvalidIdentifier,
    #[error("invalid DoH URL (must be https://): {0}")]
    InvalidUrl(String),
    #[error("invalid IPv4 address: {0}")]
    InvalidIpv4(String),
}

fn short_deterministic_hash(input: &str) -> String {
    let digest = Sha256::digest(input.as_bytes());
    let mut out = String::with_capacity(8);
    for b in &digest[..4] {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn is_allowed_controld_host(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    lower == "dns.controld.com"
        || lower == "freedns.controld.com"
        || (lower.ends_with(".dns.controld.com") && lower.len() > ".dns.controld.com".len())
}

fn sanitize_slug(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_' || ch == ' ') && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

pub fn build_personal_resolver(
    provider: PersonalProvider,
    endpoint_or_id: &str,
    display_name: Option<&str>,
    device_name: Option<&str>,
    extra_ipv4: Vec<String>,
) -> Result<ResolverProfile, PersonalDohError> {
    let input = endpoint_or_id.trim();
    if input.is_empty() {
        return Err(PersonalDohError::InvalidIdentifier);
    }

    match provider {
        PersonalProvider::NextDns => {
            if !input.chars().all(|c| c.is_ascii_alphanumeric())
                || input.len() < 4
                || input.len() > 16
            {
                return Err(PersonalDohError::InvalidIdentifier);
            }
            let dev_clean = device_name.map(str::trim).filter(|s| !s.is_empty());
            let mut parsed_url = Url::parse("https://dns.nextdns.io")
                .map_err(|e| PersonalDohError::InvalidUrl(e.to_string()))?;
            {
                let mut segs = parsed_url.path_segments_mut().map_err(|_| {
                    PersonalDohError::InvalidUrl("cannot modify NextDNS URL path".to_string())
                })?;
                segs.push(input);
                if let Some(dev) = dev_clean {
                    segs.push(dev);
                }
            }
            let doh_url = parsed_url.to_string();
            let dot_host = match device_name.map(sanitize_slug).filter(|s| !s.is_empty()) {
                Some(dev) => format!("{dev}-{input}.dns.nextdns.io"),
                None => format!("{input}.dns.nextdns.io"),
            };
            let name = display_name
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("NextDNS ({input})"));
            Ok(ResolverProfile {
                id: format!("custom-nextdns-{}", input.to_ascii_lowercase()),
                name,
                provider: "NextDNS".to_string(),
                icon_id: "nextdns".to_string(),
                category: ResolverCategory::Custom,
                ipv4: vec!["45.90.28.0".to_string(), "45.90.30.0".to_string()],
                ipv6: vec!["2a07:a8c0::".to_string(), "2a07:a8c1::".to_string()],
                doh_url,
                dot_host: Some(dot_host),
                requires_http2: false,
                dynamic_bootstrap: false,
                trust_tier: TrustTier::FilteredPublic,
                summary_en: "Personal NextDNS profile with custom blocklists & analytics"
                    .to_string(),
                summary_ru: "Персональный профиль NextDNS с собственными фильтрами".to_string(),
                trust_note_en: None,
                trust_note_ru: None,
                tags: vec![
                    "custom".to_string(),
                    "nextdns".to_string(),
                    "ipv6".to_string(),
                ],
                builtin: false,
            })
        }
        PersonalProvider::AdGuardPrivate => {
            if !input
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                || input.len() < 4
                || input.len() > 32
            {
                return Err(PersonalDohError::InvalidIdentifier);
            }
            let slug = sanitize_slug(input);
            if slug.is_empty() {
                return Err(PersonalDohError::InvalidIdentifier);
            }
            let name = display_name
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("AdGuard Private ({input})"));
            Ok(ResolverProfile {
                id: format!("custom-adguard-{slug}"),
                name,
                provider: "AdGuard Private".to_string(),
                icon_id: "adguard".to_string(),
                category: ResolverCategory::Custom,
                ipv4: vec!["94.140.14.49".to_string(), "94.140.14.59".to_string()],
                ipv6: vec![
                    "2a10:50c0::ded:ff".to_string(),
                    "2a10:50c0::dad:ff".to_string(),
                ],
                doh_url: format!("https://d.adguard-dns.com/dns-query/{input}"),
                dot_host: Some(format!("{input}.d.adguard-dns.com")),
                requires_http2: false,
                dynamic_bootstrap: false,
                trust_tier: TrustTier::FilteredPublic,
                summary_en: "Personal AdGuard Private DNS endpoint".to_string(),
                summary_ru: "Персональный сервер AdGuard Private DNS".to_string(),
                trust_note_en: None,
                trust_note_ru: None,
                tags: vec![
                    "custom".to_string(),
                    "adguard".to_string(),
                    "ipv6".to_string(),
                ],
                builtin: false,
            })
        }
        PersonalProvider::ControlD => {
            let (doh_url, slug) = if input.starts_with("https://") {
                let parsed =
                    Url::parse(input).map_err(|e| PersonalDohError::InvalidUrl(e.to_string()))?;
                if parsed.scheme() != "https" {
                    return Err(PersonalDohError::InvalidUrl(
                        "Control D endpoint must use https://".to_string(),
                    ));
                }
                let host = parsed
                    .host_str()
                    .ok_or_else(|| PersonalDohError::InvalidUrl("missing host".to_string()))?;
                if !is_allowed_controld_host(host) {
                    return Err(PersonalDohError::InvalidUrl(format!(
                        "Control D host must be *.controld.com (got '{host}')"
                    )));
                }
                let seg = parsed.path().trim_matches('/');
                if seg.is_empty()
                    || seg.len() > 64
                    || seg.contains('/')
                    || !seg
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                {
                    return Err(PersonalDohError::InvalidIdentifier);
                }
                let slug = sanitize_slug(seg);
                if slug.is_empty() {
                    return Err(PersonalDohError::InvalidIdentifier);
                }
                (parsed.to_string(), slug)
            } else {
                if input.len() > 64
                    || !input
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                {
                    return Err(PersonalDohError::InvalidIdentifier);
                }
                let slug = sanitize_slug(input);
                if slug.is_empty() {
                    return Err(PersonalDohError::InvalidIdentifier);
                }
                (format!("https://dns.controld.com/{input}"), slug)
            };
            let name = display_name
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("Control D ({slug})"));
            Ok(ResolverProfile {
                id: format!("custom-controld-{slug}"),
                name,
                provider: "Control D".to_string(),
                icon_id: "controld".to_string(),
                category: ResolverCategory::Custom,
                ipv4: vec!["76.76.2.22".to_string(), "76.76.10.22".to_string()],
                ipv6: vec!["2606:1a40::22".to_string(), "2606:1a40:1::22".to_string()],
                doh_url,
                dot_host: Some(format!("{slug}.dns.controld.com")),
                requires_http2: false,
                dynamic_bootstrap: false,
                trust_tier: TrustTier::FilteredPublic,
                summary_en: "Personal Control D custom DNS profile".to_string(),
                summary_ru: "Персональный профиль Control D".to_string(),
                trust_note_en: None,
                trust_note_ru: None,
                tags: vec![
                    "custom".to_string(),
                    "controld".to_string(),
                    "ipv6".to_string(),
                ],
                builtin: false,
            })
        }
        PersonalProvider::GenericCustom => {
            let parsed =
                Url::parse(input).map_err(|e| PersonalDohError::InvalidUrl(e.to_string()))?;
            if parsed.scheme() != "https" {
                return Err(PersonalDohError::InvalidUrl(
                    "scheme must be https".to_string(),
                ));
            }
            let host = parsed
                .host_str()
                .ok_or_else(|| PersonalDohError::InvalidUrl("missing host".to_string()))?
                .to_string();
            let mut validated_ipv4 = Vec::with_capacity(extra_ipv4.len());
            for raw_ip in extra_ipv4 {
                let trimmed = raw_ip.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let parsed_ip: Ipv4Addr = trimmed
                    .parse()
                    .map_err(|_| PersonalDohError::InvalidIpv4(trimmed.to_string()))?;
                validated_ipv4.push(parsed_ip.to_string());
            }
            let name = display_name
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| host.clone());
            let slug = sanitize_slug(&name);
            let needs_hash = slug.is_empty() || !name.is_ascii();
            let id = if slug.is_empty() {
                let hash = short_deterministic_hash(&format!("{name}\0{}", parsed.as_str()));
                format!("custom-resolver-{hash}")
            } else if needs_hash {
                let hash = short_deterministic_hash(&format!("{name}\0{}", parsed.as_str()));
                format!("custom-{slug}-{hash}")
            } else {
                format!("custom-{slug}")
            };
            Ok(ResolverProfile {
                id,
                name,
                provider: host.clone(),
                icon_id: "custom".to_string(),
                category: ResolverCategory::Custom,
                ipv4: validated_ipv4,
                ipv6: vec![],
                doh_url: parsed.to_string(),
                dot_host: Some(host),
                requires_http2: false,
                dynamic_bootstrap: true,
                trust_tier: TrustTier::CleanPublic,
                summary_en: "User-defined custom encrypted DNS resolver".to_string(),
                summary_ru: "Пользовательский зашифрованный DNS-резолвер".to_string(),
                trust_note_en: None,
                trust_note_ru: None,
                tags: vec!["custom".to_string()],
                builtin: false,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_nextdns_with_device_name() {
        let p = build_personal_resolver(
            PersonalProvider::NextDns,
            "a1b2c3",
            None,
            Some("Work PC"),
            vec![],
        )
        .unwrap();
        assert_eq!(p.doh_url, "https://dns.nextdns.io/a1b2c3/Work%20PC");
        assert_eq!(p.dot_host.as_deref(), Some("work-pc-a1b2c3.dns.nextdns.io"));
        assert_eq!(p.icon_id, "nextdns");
    }

    #[test]
    fn builds_adguard_private_and_controld() {
        let ag = build_personal_resolver(
            PersonalProvider::AdGuardPrivate,
            "myprofile9",
            Some("Home AdGuard"),
            None,
            vec![],
        )
        .unwrap();
        assert_eq!(ag.doh_url, "https://d.adguard-dns.com/dns-query/myprofile9");
        assert_eq!(ag.name, "Home AdGuard");

        let cd = build_personal_resolver(PersonalProvider::ControlD, "xyz987", None, None, vec![])
            .unwrap();
        assert_eq!(cd.doh_url, "https://dns.controld.com/xyz987");
    }

    #[test]
    fn rejects_http_custom_url() {
        let err = build_personal_resolver(
            PersonalProvider::GenericCustom,
            "http://example.com/dns-query",
            None,
            None,
            vec![],
        );
        assert!(err.is_err());
    }

    #[test]
    fn deserializes_frontend_and_legacy_personal_provider_names() {
        assert_eq!(
            serde_json::from_str::<PersonalProvider>(r#""nextdns""#).unwrap(),
            PersonalProvider::NextDns
        );
        assert_eq!(
            serde_json::from_str::<PersonalProvider>(r#""adguard-private""#).unwrap(),
            PersonalProvider::AdGuardPrivate
        );
        assert_eq!(
            serde_json::from_str::<PersonalProvider>(r#""controld-custom""#).unwrap(),
            PersonalProvider::ControlD
        );
        assert_eq!(
            serde_json::from_str::<PersonalProvider>(r#""generic""#).unwrap(),
            PersonalProvider::GenericCustom
        );

        // Legacy kebab-case aliases remain supported
        assert_eq!(
            serde_json::from_str::<PersonalProvider>(r#""next-dns""#).unwrap(),
            PersonalProvider::NextDns
        );
        assert_eq!(
            serde_json::from_str::<PersonalProvider>(r#""ad-guard-private""#).unwrap(),
            PersonalProvider::AdGuardPrivate
        );
        assert_eq!(
            serde_json::from_str::<PersonalProvider>(r#""control-d""#).unwrap(),
            PersonalProvider::ControlD
        );
        assert_eq!(
            serde_json::from_str::<PersonalProvider>(r#""generic-custom""#).unwrap(),
            PersonalProvider::GenericCustom
        );
    }

    #[test]
    fn encodes_nextdns_device_name_with_special_and_unicode_chars() {
        let p = build_personal_resolver(
            PersonalProvider::NextDns,
            "a1b2c3",
            None,
            Some("My/PC?Ноут#1"),
            vec![],
        )
        .unwrap();
        assert_eq!(
            p.doh_url,
            "https://dns.nextdns.io/a1b2c3/My%2FPC%3F%D0%9D%D0%BE%D1%83%D1%82%231"
        );
    }

    #[test]
    fn validates_generic_extra_ipv4_and_prevents_non_ascii_id_collisions() {
        assert!(matches!(
            build_personal_resolver(
                PersonalProvider::GenericCustom,
                "https://dns.example.com/dns-query",
                Some("Test"),
                None,
                vec!["not-an-ip".to_string()],
            ),
            Err(PersonalDohError::InvalidIpv4(_))
        ));
        assert!(matches!(
            build_personal_resolver(
                PersonalProvider::GenericCustom,
                "https://dns.example.com/dns-query",
                Some("Test"),
                None,
                vec!["2606:4700:4700::1111".to_string()],
            ),
            Err(PersonalDohError::InvalidIpv4(_))
        ));

        let r1 = build_personal_resolver(
            PersonalProvider::GenericCustom,
            "https://dns1.example.com/dns-query",
            Some("Домашний"),
            None,
            vec![" 1.1.1.1 ".to_string()],
        )
        .unwrap();
        let r2 = build_personal_resolver(
            PersonalProvider::GenericCustom,
            "https://dns2.example.com/dns-query",
            Some("Рабочий"),
            None,
            vec![],
        )
        .unwrap();
        assert_eq!(r1.ipv4, vec!["1.1.1.1"]);
        assert_ne!(r1.id, r2.id);
        assert!(r1.id.starts_with("custom-resolver-"));
        assert!(r2.id.starts_with("custom-resolver-"));

        // Deterministic for identical inputs
        let r1_again = build_personal_resolver(
            PersonalProvider::GenericCustom,
            "https://dns1.example.com/dns-query",
            Some("Домашний"),
            None,
            vec!["1.1.1.1".to_string()],
        )
        .unwrap();
        assert_eq!(r1.id, r1_again.id);
    }

    #[test]
    fn tightens_controld_host_and_slug_validation() {
        assert!(
            build_personal_resolver(
                PersonalProvider::ControlD,
                "https://evil.example.com/abc123",
                None,
                None,
                vec![],
            )
            .is_err()
        );
        assert!(
            build_personal_resolver(
                PersonalProvider::ControlD,
                "https://dns.controld.com/!!!",
                None,
                None,
                vec![],
            )
            .is_err()
        );
        assert!(
            build_personal_resolver(PersonalProvider::ControlD, "___", None, None, vec![],)
                .is_err()
        );
        let ok = build_personal_resolver(
            PersonalProvider::ControlD,
            "https://freedns.controld.com/p2",
            None,
            None,
            vec![],
        )
        .unwrap();
        assert_eq!(ok.id, "custom-controld-p2");
        assert_eq!(ok.dot_host.as_deref(), Some("p2.dns.controld.com"));
    }
}
