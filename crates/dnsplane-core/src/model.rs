use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResolverCategory {
    AiAccess,
    Speed,
    Privacy,
    Adblock,
    Family,
    Domestic,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrustTier {
    CleanPublic,
    FilteredPublic,
    ThirdPartySniProxy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolverProfile {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub icon_id: String,
    pub category: ResolverCategory,
    pub ipv4: Vec<String>,
    #[serde(default)]
    pub ipv6: Vec<String>,
    pub doh_url: String,
    #[serde(default)]
    pub dot_host: Option<String>,
    #[serde(default)]
    pub requires_http2: bool,
    /// When true, the provider rotates IPv4 endpoints frequently; refresh IPs from doh_url host via bootstrap DoH.
    #[serde(default)]
    pub dynamic_bootstrap: bool,
    pub trust_tier: TrustTier,
    pub summary_en: String,
    pub summary_ru: String,
    #[serde(default)]
    pub trust_note_en: Option<String>,
    #[serde(default)]
    pub trust_note_ru: Option<String>,
    /// Optional tags such as "chatgpt", "gemini", "claude", "antigravity", "adblock", "no-logs", "ipv6".
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub builtin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcludedIpEntry {
    pub ip: String,
    pub label: String,
    pub reason_en: String,
    pub reason_ru: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolverCatalog {
    pub schema_version: u32,
    pub updated_at: String,
    pub resolvers: Vec<ResolverProfile>,
    pub excluded_ips: Vec<ExcludedIpEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitDnsRule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// Domain patterns: exact ("antigravity.google"), suffix (".googleapis.com" or "openai.com"), or wildcard ("*.anthropic.com").
    pub domains: Vec<String>,
    pub primary_resolver_id: String,
    #[serde(default)]
    pub fallback_resolver_ids: Vec<String>,
    /// Synthesize empty NODATA for AAAA queries to prevent ISP IPv6 leaks on IPv4-only relays.
    #[serde(default)]
    pub block_aaaa: bool,
    /// Suppress HTTPS (Type 65) / SVCB (Type 64) records to prevent UDP/443 QUIC bypassing TCP-only SNI proxies.
    #[serde(default)]
    pub strip_https_svcb: bool,
    #[serde(default)]
    pub builtin: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum AppMode {
    #[default]
    OsNativeDoh,
    LocalSplitProxy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Language {
    #[default]
    Ru,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TargetMode {
    #[default]
    Auto,
    Vpn,
    Physical,
    Both,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowBounds {
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub y: Option<i32>,
    #[serde(default)]
    pub maximized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub mode: AppMode,
    pub theme: ThemeMode,
    pub language: Language,
    pub target_mode: TargetMode,
    pub active_resolver_id: Option<String>,
    pub default_split_upstream_id: String,
    pub fallback_split_upstream_ids: Vec<String>,
    pub encrypted_only_doh: bool,
    pub enable_ipv6_doh: bool,
    pub bypass_lan_domains: bool,
    pub close_to_tray: bool,
    pub auto_watch_network: bool,
    pub catalog_url: String,
    pub favorite_resolver_ids: Vec<String>,
    #[serde(default)]
    pub settings_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_bounds: Option<WindowBounds>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            mode: AppMode::OsNativeDoh,
            theme: ThemeMode::Dark,
            language: Language::Ru,
            target_mode: TargetMode::Auto,
            active_resolver_id: None,
            default_split_upstream_id: "cloudflare".to_string(),
            fallback_split_upstream_ids: vec!["google".to_string(), "yandex-basic".to_string()],
            encrypted_only_doh: true,
            enable_ipv6_doh: true,
            bypass_lan_domains: true,
            close_to_tray: false,
            auto_watch_network: true,
            catalog_url:
                "https://raw.githubusercontent.com/hiez1337/dnsplane/main/catalog/resolvers.v1.json"
                    .to_string(),
            favorite_resolver_ids: vec![
                "cloudflare".to_string(),
                "geohide".to_string(),
                "magicdns".to_string(),
                "adguard-default".to_string(),
            ],
            settings_version: 2,
            window_bounds: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserBundle {
    pub schema_version: u32,
    pub settings: AppSettings,
    #[serde(default)]
    pub custom_resolvers: Vec<ResolverProfile>,
    #[serde(default)]
    pub split_rules: Vec<SplitDnsRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterDnsSnapshot {
    pub interface_guid: String,
    pub interface_index: u32,
    pub name: String,
    pub description: String,
    pub is_vpn: bool,
    pub ipv4_dhcp: bool,
    pub ipv4_dns: Vec<String>,
    #[serde(default)]
    pub ipv6_enabled: bool,
    pub ipv6_dhcp: bool,
    pub ipv6_dns: Vec<String>,
    /// Per-interface DohFlags keyed by DNS IP (IPv4 or IPv6).
    #[serde(default)]
    pub doh_flags: HashMap<String, u64>,
    /// Effective per-interface DoH URLs at capture time. Absent in older backups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doh_templates: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NrptRuleSnapshot {
    pub name: String,
    pub namespace: Vec<String>,
    pub generic_dns_servers: Vec<String>,
    pub comment: Option<String>,
    pub is_flagged: bool,
    pub flag_reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSnapshot {
    pub id: String,
    pub label: String,
    pub created_at: DateTime<Utc>,
    pub adapters: Vec<AdapterDnsSnapshot>,
    pub nrpt_rules: Vec<NrptRuleSnapshot>,
}
