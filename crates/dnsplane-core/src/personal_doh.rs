use crate::model::{ResolverCategory, ResolverProfile, TrustTier};
use serde::{Deserialize, Serialize};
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
            if !input.chars().all(|c| c.is_ascii_alphanumeric()) || input.len() < 4 || input.len() > 16 {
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
                summary_en: "Personal NextDNS profile with custom blocklists & analytics".to_string(),
                summary_ru: "Персональный профиль NextDNS с собственными фильтрами".to_string(),
                trust_note_en: None,
                trust_note_ru: None,
                tags: vec!["custom".to_string(), "nextdns".to_string(), "ipv6".to_string()],
                builtin: false,
            })
        }
        PersonalProvider::AdGuardPrivate => {
            if !input.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                || input.len() < 4
                || input.len() > 32
            {
                return Err(PersonalDohError::InvalidIdentifier);
            }
            let name = display_name
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("AdGuard Private ({input})"));
            Ok(ResolverProfile {
                id: format!("custom-adguard-{}", sanitize_slug(input)),
                name,
                provider: "AdGuard Private".to_string(),
                icon_id: "adguard".to_string(),
                category: ResolverCategory::Custom,
                ipv4: vec!["94.140.14.49".to_string(), "94.140.14.59".to_string()],
                ipv6: vec!["2a10:50c0::ded:ff".to_string(), "2a10:50c0::dad:ff".to_string()],
                doh_url: format!("https://d.adguard-dns.com/dns-query/{input}"),
                dot_host: Some(format!("{input}.d.adguard-dns.com")),
                requires_http2: false,
                dynamic_bootstrap: false,
                trust_tier: TrustTier::FilteredPublic,
                summary_en: "Personal AdGuard Private DNS endpoint".to_string(),
                summary_ru: "Персональный сервер AdGuard Private DNS".to_string(),
                trust_note_en: None,
                trust_note_ru: None,
                tags: vec!["custom".to_string(), "adguard".to_string(), "ipv6".to_string()],
                builtin: false,
            })
        }
        PersonalProvider::ControlD => {
            let (doh_url, slug) = if input.starts_with("https://") {
                let parsed = Url::parse(input)
                    .map_err(|e| PersonalDohError::InvalidUrl(e.to_string()))?;
                let seg = parsed.path().trim_matches('/');
                if seg.is_empty() {
                    return Err(PersonalDohError::InvalidIdentifier);
                }
                (parsed.to_string(), sanitize_slug(seg))
            } else {
                if !input.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                    return Err(PersonalDohError::InvalidIdentifier);
                }
                (
                    format!("https://dns.controld.com/{input}"),
                    sanitize_slug(input),
                )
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
                tags: vec!["custom".to_string(), "controld".to_string(), "ipv6".to_string()],
                builtin: false,
            })
        }
        PersonalProvider::GenericCustom => {
            let parsed = Url::parse(input)
                .map_err(|e| PersonalDohError::InvalidUrl(e.to_string()))?;
            if parsed.scheme() != "https" {
                return Err(PersonalDohError::InvalidUrl("scheme must be https".to_string()));
            }
            let host = parsed
                .host_str()
                .ok_or_else(|| PersonalDohError::InvalidUrl("missing host".to_string()))?
                .to_string();
            let name = display_name
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| host.clone());
            let slug = sanitize_slug(&name);
            let id = format!(
                "custom-{}",
                if slug.is_empty() {
                    "resolver".to_string()
                } else {
                    slug
                }
            );
            Ok(ResolverProfile {
                id,
                name,
                provider: host.clone(),
                icon_id: "custom".to_string(),
                category: ResolverCategory::Custom,
                ipv4: extra_ipv4,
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

        let cd = build_personal_resolver(
            PersonalProvider::ControlD,
            "xyz987",
            None,
            None,
            vec![],
        )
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
}
