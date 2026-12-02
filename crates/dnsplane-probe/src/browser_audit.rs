use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use url::Url;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BrowserDnsMode {
    SystemDefault,
    Disabled,
    AutomaticSecure,
    CustomSecure,
    PolicyEnforced,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDnsFinding {
    #[serde(default)]
    pub browser_id: String,
    pub browser: String,
    pub mode: BrowserDnsMode,
    pub bypasses_system_dns: bool,
    pub doh_template: Option<String>,
    #[serde(default)]
    pub policy_scope: Option<String>,
    #[serde(default)]
    pub can_manage_policy: bool,
    pub detail_en: String,
    pub detail_ru: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "kebab-case")]
pub enum BrowserPolicyAction {
    ApplyDoh {
        #[serde(rename = "dohUrl", alias = "doh_url")]
        doh_url: String,
    },
    FollowSystemDns,
    ResetPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PolicyEngine {
    Chromium,
    Firefox,
}

#[derive(Debug, Clone, Copy)]
struct ManagedBrowserPolicySpec {
    id: &'static str,
    display_name: &'static str,
    policy_subkey: &'static str,
    engine: PolicyEngine,
}

const MANAGED_BROWSER_POLICIES: &[ManagedBrowserPolicySpec] = &[
    ManagedBrowserPolicySpec {
        id: "chrome",
        display_name: "Google Chrome",
        policy_subkey: r"Software\Policies\Google\Chrome",
        engine: PolicyEngine::Chromium,
    },
    ManagedBrowserPolicySpec {
        id: "edge",
        display_name: "Microsoft Edge",
        policy_subkey: r"Software\Policies\Microsoft\Edge",
        engine: PolicyEngine::Chromium,
    },
    ManagedBrowserPolicySpec {
        id: "yandex",
        display_name: "Yandex Browser",
        policy_subkey: r"Software\Policies\YandexBrowser",
        engine: PolicyEngine::Chromium,
    },
    ManagedBrowserPolicySpec {
        id: "brave",
        display_name: "Brave",
        policy_subkey: r"Software\Policies\BraveSoftware\Brave",
        engine: PolicyEngine::Chromium,
    },
    ManagedBrowserPolicySpec {
        id: "vivaldi",
        display_name: "Vivaldi",
        policy_subkey: r"Software\Policies\Vivaldi",
        engine: PolicyEngine::Chromium,
    },
    ManagedBrowserPolicySpec {
        id: "chromium",
        display_name: "Chromium",
        policy_subkey: r"Software\Policies\Chromium",
        engine: PolicyEngine::Chromium,
    },
    ManagedBrowserPolicySpec {
        id: "firefox",
        display_name: "Mozilla Firefox",
        policy_subkey: r"Software\Policies\Mozilla\Firefox\DNSOverHTTPS",
        engine: PolicyEngine::Firefox,
    },
];

fn find_managed_browser(browser_id: &str) -> Result<&'static ManagedBrowserPolicySpec> {
    let needle = browser_id.trim();
    MANAGED_BROWSER_POLICIES
        .iter()
        .find(|spec| {
            spec.id.eq_ignore_ascii_case(needle) || spec.display_name.eq_ignore_ascii_case(needle)
        })
        .with_context(|| {
            format!(
                "Browser '{browser_id}' does not support Windows Secure DNS policy management (supported: chrome, edge, yandex, brave, vivaldi, chromium, firefox)"
            )
        })
}

fn normalize_doh_policy_url(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("DoH URL cannot be empty");
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        bail!("DoH URL cannot contain whitespace or control characters");
    }
    let for_parse = trimmed.replace("{?dns}", "");
    let parsed = Url::parse(&for_parse).with_context(|| format!("Invalid DoH URL '{trimmed}'"))?;
    if parsed.scheme() != "https" {
        bail!(
            "Browser Secure DNS policy requires an https:// URL (got '{}')",
            parsed.scheme()
        );
    }
    if parsed.host_str().is_none_or(|h| h.is_empty()) {
        bail!("DoH URL must contain a valid hostname");
    }
    Ok(trimmed.to_string())
}

/// Validates that `browser_id` supports Windows Secure DNS policies and that any DoH URL is `https://`.
/// On Windows, `HKLM\Software\Policies` and `HKCU\Software\Policies` always require elevation to modify.
pub fn validate_browser_policy(browser_id: &str, action: &BrowserPolicyAction) -> Result<()> {
    let _spec = find_managed_browser(browser_id)?;
    if let BrowserPolicyAction::ApplyDoh { doh_url } = action {
        normalize_doh_policy_url(doh_url)?;
    }
    Ok(())
}

fn delete_value_if_present(key: &RegKey, name: &str) -> Result<()> {
    match key.delete_value(name) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("failed to delete registry value '{name}'")),
    }
}

fn cleanup_empty_subkey(root: &RegKey, subkey: &str) {
    if let Ok(key) = root.open_subkey_with_flags(subkey, KEY_READ) {
        let has_values = key.enum_values().next().is_some();
        let has_subkeys = key.enum_keys().next().is_some();
        drop(key);
        if !has_values && !has_subkeys {
            let _ = root.delete_subkey(subkey);
        }
    }
}

fn apply_browser_policy_in_regkey(
    root: &RegKey,
    subkey: &str,
    engine: PolicyEngine,
    action: &BrowserPolicyAction,
) -> Result<()> {
    match engine {
        PolicyEngine::Chromium => match action {
            BrowserPolicyAction::ApplyDoh { doh_url } => {
                let normalized = normalize_doh_policy_url(doh_url)?;
                let (key, _) = root
                    .create_subkey(subkey)
                    .with_context(|| format!("failed to create policy key '{subkey}'"))?;
                key.set_value("DnsOverHttpsMode", &"secure")?;
                key.set_value("DnsOverHttpsTemplates", &normalized)?;
            }
            BrowserPolicyAction::FollowSystemDns => {
                let (key, _) = root
                    .create_subkey(subkey)
                    .with_context(|| format!("failed to create policy key '{subkey}'"))?;
                key.set_value("DnsOverHttpsMode", &"off")?;
                delete_value_if_present(&key, "DnsOverHttpsTemplates")?;
            }
            BrowserPolicyAction::ResetPolicy => {
                match root.open_subkey_with_flags(subkey, KEY_READ | KEY_WRITE) {
                    Ok(key) => {
                        delete_value_if_present(&key, "DnsOverHttpsMode")?;
                        delete_value_if_present(&key, "DnsOverHttpsTemplates")?;
                        drop(key);
                        cleanup_empty_subkey(root, subkey);
                    }
                    Err(e) if e.kind() == ErrorKind::NotFound => {}
                    Err(e) => {
                        return Err(e)
                            .with_context(|| format!("failed to open policy key '{subkey}'"));
                    }
                }
            }
        },
        PolicyEngine::Firefox => match action {
            BrowserPolicyAction::ApplyDoh { doh_url } => {
                let normalized = normalize_doh_policy_url(doh_url)?;
                let ff_url = normalized.strip_suffix("{?dns}").unwrap_or(&normalized);
                let (key, _) = root
                    .create_subkey(subkey)
                    .with_context(|| format!("failed to create policy key '{subkey}'"))?;
                key.set_value("Enabled", &1u32)?;
                key.set_value("ProviderURL", &ff_url)?;
            }
            BrowserPolicyAction::FollowSystemDns => {
                let (key, _) = root
                    .create_subkey(subkey)
                    .with_context(|| format!("failed to create policy key '{subkey}'"))?;
                key.set_value("Enabled", &0u32)?;
                delete_value_if_present(&key, "ProviderURL")?;
            }
            BrowserPolicyAction::ResetPolicy => {
                match root.open_subkey_with_flags(subkey, KEY_READ | KEY_WRITE) {
                    Ok(key) => {
                        delete_value_if_present(&key, "Enabled")?;
                        delete_value_if_present(&key, "ProviderURL")?;
                        delete_value_if_present(&key, "Locked")?;
                        delete_value_if_present(&key, "Fallback")?;
                        drop(key);
                        cleanup_empty_subkey(root, subkey);
                    }
                    Err(e) if e.kind() == ErrorKind::NotFound => {}
                    Err(e) => {
                        return Err(e)
                            .with_context(|| format!("failed to open policy key '{subkey}'"));
                    }
                }
            }
        },
    }
    Ok(())
}

/// Applies or resets the Windows Secure DNS policy for a supported browser in `HKLM`
/// (the official Windows Group Policy hive) and cleans any shadowed per-user `HKCU` values.
/// Returns a concise human-readable summary of what was changed.
pub fn apply_browser_policy(browser_id: &str, action: &BrowserPolicyAction) -> Result<String> {
    let spec = find_managed_browser(browser_id)?;
    if let BrowserPolicyAction::ApplyDoh { doh_url } = action {
        normalize_doh_policy_url(doh_url)?;
    }

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    apply_browser_policy_in_regkey(&hklm, spec.policy_subkey, spec.engine, action)?;

    // Always clean any shadowed per-user HKCU policy values so HKLM stays the single source of truth
    // and ResetPolicy leaves zero stale overrides behind.
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = apply_browser_policy_in_regkey(
        &hkcu,
        spec.policy_subkey,
        spec.engine,
        &BrowserPolicyAction::ResetPolicy,
    );

    let summary = match action {
        BrowserPolicyAction::ApplyDoh { doh_url } => format!(
            "{} (HKLM): Secure DNS policy set to {}",
            spec.display_name,
            doh_url.trim()
        ),
        BrowserPolicyAction::FollowSystemDns => format!(
            "{} (HKLM): browser Secure DNS disabled (follows Windows DNS)",
            spec.display_name
        ),
        BrowserPolicyAction::ResetPolicy => format!(
            "{} (HKLM): Windows Secure DNS policy removed",
            spec.display_name
        ),
    };
    Ok(summary)
}

/// Read-only audit of Chromium-family browsers (Chrome, Edge, Yandex, Brave, Vivaldi, Opera, Chromium)
/// and Gecko browsers (Firefox, Zen) to detect when browser-level Secure DNS silently bypasses Windows DNS or Split-DNS.
pub fn audit_installed_browsers() -> Vec<BrowserDnsFinding> {
    let mut findings = Vec::new();
    let local_app_data = std::env::var("LOCALAPPDATA").ok().map(PathBuf::from);
    let roaming_app_data = std::env::var("APPDATA").ok().map(PathBuf::from);

    let chromium_specs: &[(&str, &str, &str, &str)] = &[
        (
            "chrome",
            "Google Chrome",
            r"Google\Chrome\User Data\Local State",
            r"Software\Policies\Google\Chrome",
        ),
        (
            "edge",
            "Microsoft Edge",
            r"Microsoft\Edge\User Data\Local State",
            r"Software\Policies\Microsoft\Edge",
        ),
        (
            "yandex",
            "Yandex Browser",
            r"Yandex\YandexBrowser\User Data\Local State",
            r"Software\Policies\YandexBrowser",
        ),
        (
            "brave",
            "Brave",
            r"BraveSoftware\Brave-Browser\User Data\Local State",
            r"Software\Policies\BraveSoftware\Brave",
        ),
        (
            "vivaldi",
            "Vivaldi",
            r"Vivaldi\User Data\Local State",
            r"Software\Policies\Vivaldi",
        ),
        (
            "chromium",
            "Chromium",
            r"Chromium\User Data\Local State",
            r"Software\Policies\Chromium",
        ),
    ];

    if let Some(ref local) = local_app_data {
        for &(id, name, rel_path, policy_subkey) in chromium_specs {
            let path = local.join(rel_path);
            let policy = read_chromium_policy(policy_subkey);
            if let Some((mode_str, tpl, scope)) = policy {
                let (mode, bypass) = classify_chromium_mode(&mode_str);
                let (detail_en, detail_ru) = match mode {
                    BrowserDnsMode::Disabled => (
                        format!(
                            "Managed by Windows policy ({scope}): Secure DNS is OFF — follows Windows DNS / Split-DNS."
                        ),
                        format!(
                            "Политика Windows ({scope}): Secure DNS выключен — браузер использует системный DNS / Split-DNS."
                        ),
                    ),
                    BrowserDnsMode::CustomSecure => (
                        format!(
                            "Managed by Windows policy ({scope}): forced Secure DNS ({}).",
                            tpl.as_deref().unwrap_or("custom")
                        ),
                        format!(
                            "Политика Windows ({scope}): принудительный Secure DNS ({}).",
                            tpl.as_deref().unwrap_or("свой сервер")
                        ),
                    ),
                    BrowserDnsMode::AutomaticSecure => (
                        format!(
                            "Managed by Windows policy ({scope}): Automatic Secure DNS (DnsOverHttpsMode={mode_str})."
                        ),
                        format!(
                            "Политика Windows ({scope}): авто-режим Secure DNS (DnsOverHttpsMode={mode_str})."
                        ),
                    ),
                    _ => (
                        format!(
                            "Managed by Windows policy ({scope}): DnsOverHttpsMode={mode_str}."
                        ),
                        format!("Задано политикой Windows ({scope}): DnsOverHttpsMode={mode_str}."),
                    ),
                };
                findings.push(BrowserDnsFinding {
                    browser_id: id.to_string(),
                    browser: name.to_string(),
                    mode: BrowserDnsMode::PolicyEnforced,
                    bypasses_system_dns: bypass,
                    doh_template: tpl,
                    policy_scope: Some(scope.to_string()),
                    can_manage_policy: true,
                    detail_en,
                    detail_ru,
                });
                continue;
            }
            if path.exists() {
                let mut finding = parse_chromium_local_state(name, &path);
                finding.browser_id = id.to_string();
                finding.can_manage_policy = true;
                findings.push(finding);
            }
        }
    }

    if let Some(ref roaming) = roaming_app_data {
        let opera = roaming.join(r"Opera Software\Opera Stable\Local State");
        if opera.exists() {
            let mut finding = parse_chromium_local_state("Opera", &opera);
            finding.browser_id = "opera".to_string();
            finding.can_manage_policy = false;
            findings.push(finding);
        }
        let opera_gx = roaming.join(r"Opera Software\Opera GX Stable\Local State");
        if opera_gx.exists() {
            let mut finding = parse_chromium_local_state("Opera GX", &opera_gx);
            finding.browser_id = "opera-gx".to_string();
            finding.can_manage_policy = false;
            findings.push(finding);
        }
        let ff_dir = roaming.join(r"Mozilla\Firefox");
        let ff_policy = read_firefox_policy(r"Software\Policies\Mozilla\Firefox\DNSOverHTTPS");
        if let Some((enabled, provider_url, scope)) = ff_policy {
            let (detail_en, detail_ru) = if enabled {
                (
                    format!(
                        "Managed by Windows policy ({scope}): Firefox DoH enabled ({}).",
                        provider_url.as_deref().unwrap_or("default")
                    ),
                    format!(
                        "Политика Windows ({scope}): DoH в Firefox включён ({}).",
                        provider_url.as_deref().unwrap_or("по умолчанию")
                    ),
                )
            } else {
                (
                    format!(
                        "Managed by Windows policy ({scope}): Firefox DoH disabled — follows Windows DNS."
                    ),
                    format!(
                        "Политика Windows ({scope}): DoH в Firefox выключен — используется системный DNS Windows."
                    ),
                )
            };
            findings.push(BrowserDnsFinding {
                browser_id: "firefox".to_string(),
                browser: "Mozilla Firefox".to_string(),
                mode: BrowserDnsMode::PolicyEnforced,
                bypasses_system_dns: enabled,
                doh_template: if enabled { provider_url } else { None },
                policy_scope: Some(scope.to_string()),
                can_manage_policy: true,
                detail_en,
                detail_ru,
            });
        } else if ff_dir.exists() {
            let mut finding = audit_gecko_browser("Mozilla Firefox", &ff_dir);
            finding.browser_id = "firefox".to_string();
            finding.can_manage_policy = true;
            findings.push(finding);
        }
        let zen_dir = roaming.join("zen");
        if zen_dir.exists() {
            let mut finding = audit_gecko_browser("Zen Browser", &zen_dir);
            finding.browser_id = "zen".to_string();
            finding.can_manage_policy = false;
            findings.push(finding);
        }
    }

    findings
}

fn read_chromium_policy(subkey: &str) -> Option<(String, Option<String>, &'static str)> {
    for (root, scope) in [(HKEY_LOCAL_MACHINE, "HKLM"), (HKEY_CURRENT_USER, "HKCU")] {
        if let Ok(key) = RegKey::predef(root).open_subkey(subkey)
            && let Ok(mode) = key.get_value::<String, _>("DnsOverHttpsMode")
        {
            let tpl = key
                .get_value::<String, _>("DnsOverHttpsTemplates")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            return Some((mode, tpl, scope));
        }
    }
    None
}

fn read_firefox_policy(subkey: &str) -> Option<(bool, Option<String>, &'static str)> {
    for (root, scope) in [(HKEY_LOCAL_MACHINE, "HKLM"), (HKEY_CURRENT_USER, "HKCU")] {
        if let Ok(key) = RegKey::predef(root).open_subkey(subkey)
            && let Ok(enabled_raw) = key.get_value::<u32, _>("Enabled")
        {
            let provider = key
                .get_value::<String, _>("ProviderURL")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            return Some((enabled_raw != 0, provider, scope));
        }
    }
    None
}

fn classify_chromium_mode(mode_str: &str) -> (BrowserDnsMode, bool) {
    match mode_str.trim().to_ascii_lowercase().as_str() {
        "off" => (BrowserDnsMode::Disabled, false),
        "secure" => (BrowserDnsMode::CustomSecure, true),
        "automatic" => (BrowserDnsMode::AutomaticSecure, true),
        _ => (BrowserDnsMode::SystemDefault, false),
    }
}

pub fn parse_chromium_local_state(browser: &str, path: &Path) -> BrowserDnsFinding {
    let raw = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            return BrowserDnsFinding {
                browser_id: String::new(),
                browser: browser.to_string(),
                mode: BrowserDnsMode::SystemDefault,
                bypasses_system_dns: false,
                doh_template: None,
                policy_scope: None,
                can_manage_policy: false,
                detail_en: format!("Could not read Local State: {e}"),
                detail_ru: format!("Не удалось прочитать Local State: {e}"),
            };
        }
    };
    parse_chromium_local_state_str(browser, &raw)
}

pub fn parse_chromium_local_state_str(browser: &str, raw_json: &str) -> BrowserDnsFinding {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return BrowserDnsFinding {
            browser_id: String::new(),
            browser: browser.to_string(),
            mode: BrowserDnsMode::SystemDefault,
            bypasses_system_dns: false,
            doh_template: None,
            policy_scope: None,
            can_manage_policy: false,
            detail_en: "Malformed Local State JSON".to_string(),
            detail_ru: "Некорректный JSON в Local State".to_string(),
        };
    };

    let doh = val.get("dns_over_https");
    let mode_str = doh
        .and_then(|d| d.get("mode"))
        .and_then(|v| v.as_str())
        .unwrap_or("automatic");
    let templates = doh
        .and_then(|d| d.get("templates"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let (mode, bypass) = classify_chromium_mode(mode_str);
    let (detail_en, detail_ru) = match mode {
        BrowserDnsMode::Disabled => (
            "Secure DNS is OFF — browser uses Windows system DNS / Split-DNS cleanly.".to_string(),
            "Secure DNS выключен — браузер корректно использует системный DNS / Split-DNS.".to_string(),
        ),
        BrowserDnsMode::CustomSecure => (
            format!(
                "Custom Secure DNS active ({}) — bypasses Windows DNS & Split-DNS! Disable in chrome://settings/security to follow DNSPlane.",
                templates.as_deref().unwrap_or("custom")
            ),
            format!(
                "Включён собственный Secure DNS ({}) — обходит системный DNS и Split-DNS! Отключите в настройках безопасности браузера.",
                templates.as_deref().unwrap_or("свой сервер")
            ),
        ),
        BrowserDnsMode::AutomaticSecure => (
            "Automatic Secure DNS enabled — browser may auto-upgrade to its own DoH provider and bypass Split-DNS.".to_string(),
            "Включён авто-режим Secure DNS — браузер может самостоятельно переключаться на DoH в обход Split-DNS.".to_string(),
        ),
        _ => (
            "Uses system DNS settings.".to_string(),
            "Использует системные настройки DNS.".to_string(),
        ),
    };

    BrowserDnsFinding {
        browser_id: String::new(),
        browser: browser.to_string(),
        mode,
        bypasses_system_dns: bypass,
        doh_template: templates,
        policy_scope: None,
        can_manage_policy: false,
        detail_en,
        detail_ru,
    }
}

fn audit_gecko_browser(browser_name: &str, profile_root: &Path) -> BrowserDnsFinding {
    let profiles_dir = profile_root.join("Profiles");
    if let Ok(entries) = fs::read_dir(&profiles_dir) {
        let mut candidates: Vec<(u8, BrowserDnsFinding)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let prefs = path.join("prefs.js");
            if prefs.exists()
                && let Ok(content) = fs::read_to_string(&prefs)
            {
                let mut finding = parse_firefox_prefs_str(&content);
                finding.browser = browser_name.to_string();
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                // Prioritize profiles with explicit TRR override, then *.default-release over legacy *.default.
                let priority = if finding.bypasses_system_dns {
                    0
                } else if name.ends_with(".default-release") || name.contains("default (release)") {
                    1
                } else if finding.mode != BrowserDnsMode::SystemDefault {
                    2
                } else {
                    3
                };
                candidates.push((priority, finding));
            }
        }
        candidates.sort_by_key(|(prio, _)| *prio);
        if let Some((_, best)) = candidates.into_iter().next() {
            return best;
        }
    }
    BrowserDnsFinding {
        browser_id: String::new(),
        browser: browser_name.to_string(),
        mode: BrowserDnsMode::SystemDefault,
        bypasses_system_dns: false,
        doh_template: None,
        policy_scope: None,
        can_manage_policy: false,
        detail_en: "Default profile uses system DNS or no custom TRR override found.".to_string(),
        detail_ru: "Профиль использует системный DNS (переопределение TRR не найдено).".to_string(),
    }
}

pub fn parse_firefox_prefs_str(content: &str) -> BrowserDnsFinding {
    let mut trr_mode: Option<i32> = None;
    let mut trr_uri: Option<String> = None;

    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("user_pref(\"network.trr.mode\",") {
            let num = rest.trim().trim_end_matches(");").trim();
            if let Ok(v) = num.parse::<i32>() {
                trr_mode = Some(v);
            }
        } else if let Some(rest) = trimmed.strip_prefix("user_pref(\"network.trr.uri\",") {
            let val = rest.trim().trim_end_matches(");").trim().trim_matches('"');
            if !val.is_empty() {
                trr_uri = Some(val.to_string());
            }
        }
    }

    match trr_mode {
        Some(5) => BrowserDnsFinding {
            browser_id: "firefox".to_string(),
            browser: "Mozilla Firefox".to_string(),
            mode: BrowserDnsMode::Disabled,
            bypasses_system_dns: false,
            doh_template: trr_uri,
            policy_scope: None,
            can_manage_policy: true,
            detail_en: "Firefox DoH (TRR mode 5) is explicitly OFF — follows Windows DNS."
                .to_string(),
            detail_ru: "DoH в Firefox (TRR=5) отключён — используется системный DNS Windows."
                .to_string(),
        },
        Some(2) | Some(3) => BrowserDnsFinding {
            browser_id: "firefox".to_string(),
            browser: "Mozilla Firefox".to_string(),
            mode: BrowserDnsMode::CustomSecure,
            bypasses_system_dns: true,
            doh_template: trr_uri.clone(),
            policy_scope: None,
            can_manage_policy: true,
            detail_en: format!(
                "Firefox TRR mode {} active ({}) — bypasses Windows DNS & Split-DNS.",
                trr_mode.unwrap_or(2),
                trr_uri.as_deref().unwrap_or("default")
            ),
            detail_ru: format!(
                "В Firefox активен встроенный DoH (TRR={}) — обходит системный DNS и Split-DNS.",
                trr_mode.unwrap_or(2)
            ),
        },
        _ => BrowserDnsFinding {
            browser_id: "firefox".to_string(),
            browser: "Mozilla Firefox".to_string(),
            mode: BrowserDnsMode::SystemDefault,
            bypasses_system_dns: false,
            doh_template: trr_uri,
            policy_scope: None,
            can_manage_policy: true,
            detail_en: "Firefox uses default DNS configuration.".to_string(),
            detail_ru: "Firefox использует стандартные настройки DNS.".to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempRegKeyGuard {
        subkey: String,
    }

    impl Drop for TempRegKeyGuard {
        fn drop(&mut self) {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let _ = hkcu.delete_subkey_all(&self.subkey);
        }
    }

    #[test]
    fn parses_chromium_custom_and_disabled_doh() {
        let f1 = parse_chromium_local_state_str(
            "Google Chrome",
            r#"{"dns_over_https":{"mode":"secure","templates":"https://dns.google/dns-query"}}"#,
        );
        assert_eq!(f1.mode, BrowserDnsMode::CustomSecure);
        assert!(f1.bypasses_system_dns);
        assert_eq!(
            f1.doh_template.as_deref(),
            Some("https://dns.google/dns-query")
        );

        let f2 = parse_chromium_local_state_str(
            "Microsoft Edge",
            r#"{"dns_over_https":{"mode":"off"}}"#,
        );
        assert_eq!(f2.mode, BrowserDnsMode::Disabled);
        assert!(!f2.bypasses_system_dns);
    }

    #[test]
    fn parses_firefox_trr_modes() {
        let f_on = parse_firefox_prefs_str(
            "user_pref(\"network.trr.mode\", 3);\nuser_pref(\"network.trr.uri\", \"https://mozilla.cloudflare-dns.com/dns-query\");",
        );
        assert_eq!(f_on.mode, BrowserDnsMode::CustomSecure);
        assert!(f_on.bypasses_system_dns);

        let f_off = parse_firefox_prefs_str("user_pref(\"network.trr.mode\", 5);");
        assert_eq!(f_off.mode, BrowserDnsMode::Disabled);
        assert!(!f_off.bypasses_system_dns);
    }

    #[test]
    fn validates_doh_policy_urls_and_browser_ids() {
        assert_eq!(
            normalize_doh_policy_url("  https://dns.comss.one/dns-query{?dns} ").unwrap(),
            "https://dns.comss.one/dns-query{?dns}"
        );
        assert!(normalize_doh_policy_url("http://dns.comss.one/dns-query").is_err());
        assert!(normalize_doh_policy_url("https://dns.comss.one/dns query").is_err());
        assert!(normalize_doh_policy_url("").is_err());

        assert!(find_managed_browser("yandex").is_ok());
        assert!(find_managed_browser("Yandex Browser").is_ok());
        assert!(find_managed_browser("firefox").is_ok());
        assert!(find_managed_browser("opera").is_err());
        assert!(find_managed_browser("unknown-browser").is_err());

        // Windows Software\Policies validation accepts managed browsers and rejects unsupported ones.
        assert!(validate_browser_policy("chrome", &BrowserPolicyAction::FollowSystemDns).is_ok());
        assert!(
            validate_browser_policy(
                "yandex",
                &BrowserPolicyAction::ApplyDoh {
                    doh_url: "https://dns.comss.one/dns-query".to_string()
                }
            )
            .is_ok()
        );
        assert!(validate_browser_policy("firefox", &BrowserPolicyAction::ResetPolicy).is_ok());
        assert!(validate_browser_policy("opera", &BrowserPolicyAction::ResetPolicy).is_err());
    }

    #[test]
    fn chromium_policy_roundtrip_in_isolated_temp_regkey() {
        let base = format!(
            r"Software\DNSPlane_UnitTest_{}_Chromium",
            std::process::id()
        );
        let _guard = TempRegKeyGuard {
            subkey: base.clone(),
        };
        let subkey = format!(r"{base}\YandexBrowser");
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        // 1. Apply custom DoH
        apply_browser_policy_in_regkey(
            &hkcu,
            &subkey,
            PolicyEngine::Chromium,
            &BrowserPolicyAction::ApplyDoh {
                doh_url: "https://dns.comss.one/dns-query".to_string(),
            },
        )
        .unwrap();
        let key = hkcu.open_subkey(&subkey).unwrap();
        assert_eq!(
            key.get_value::<String, _>("DnsOverHttpsMode").unwrap(),
            "secure"
        );
        assert_eq!(
            key.get_value::<String, _>("DnsOverHttpsTemplates").unwrap(),
            "https://dns.comss.one/dns-query"
        );
        drop(key);

        // 2. Follow system DNS
        apply_browser_policy_in_regkey(
            &hkcu,
            &subkey,
            PolicyEngine::Chromium,
            &BrowserPolicyAction::FollowSystemDns,
        )
        .unwrap();
        let key = hkcu.open_subkey(&subkey).unwrap();
        assert_eq!(
            key.get_value::<String, _>("DnsOverHttpsMode").unwrap(),
            "off"
        );
        assert!(key.get_value::<String, _>("DnsOverHttpsTemplates").is_err());
        drop(key);

        // 3. Reset policy removes values and cleans up empty leaf subkey
        apply_browser_policy_in_regkey(
            &hkcu,
            &subkey,
            PolicyEngine::Chromium,
            &BrowserPolicyAction::ResetPolicy,
        )
        .unwrap();
        assert!(hkcu.open_subkey(&subkey).is_err());
    }

    #[test]
    fn firefox_policy_roundtrip_in_isolated_temp_regkey() {
        let base = format!(r"Software\DNSPlane_UnitTest_{}_Firefox", std::process::id());
        let _guard = TempRegKeyGuard {
            subkey: base.clone(),
        };
        let subkey = format!(r"{base}\DNSOverHTTPS");
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);

        // 1. Apply custom DoH (strips {?dns} template suffix for Firefox ProviderURL)
        apply_browser_policy_in_regkey(
            &hkcu,
            &subkey,
            PolicyEngine::Firefox,
            &BrowserPolicyAction::ApplyDoh {
                doh_url: "https://dns.magicdns.ru/dns-query{?dns}".to_string(),
            },
        )
        .unwrap();
        let key = hkcu.open_subkey(&subkey).unwrap();
        assert_eq!(key.get_value::<u32, _>("Enabled").unwrap(), 1);
        assert_eq!(
            key.get_value::<String, _>("ProviderURL").unwrap(),
            "https://dns.magicdns.ru/dns-query"
        );
        drop(key);

        // 2. Follow system DNS
        apply_browser_policy_in_regkey(
            &hkcu,
            &subkey,
            PolicyEngine::Firefox,
            &BrowserPolicyAction::FollowSystemDns,
        )
        .unwrap();
        let key = hkcu.open_subkey(&subkey).unwrap();
        assert_eq!(key.get_value::<u32, _>("Enabled").unwrap(), 0);
        assert!(key.get_value::<String, _>("ProviderURL").is_err());
        drop(key);

        // 3. Reset policy cleans values and removes empty key
        apply_browser_policy_in_regkey(
            &hkcu,
            &subkey,
            PolicyEngine::Firefox,
            &BrowserPolicyAction::ResetPolicy,
        )
        .unwrap();
        assert!(hkcu.open_subkey(&subkey).is_err());
    }
}
