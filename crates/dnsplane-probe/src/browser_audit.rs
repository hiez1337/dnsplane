use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BrowserDnsMode {
    SystemDefault,
    Disabled,
    AutomaticSecure,
    CustomSecure,
    PolicyEnforced,
    NotInstalled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserDnsFinding {
    pub browser: String,
    pub mode: BrowserDnsMode,
    pub bypasses_system_dns: bool,
    pub doh_template: Option<String>,
    pub detail_en: String,
    pub detail_ru: String,
}

/// Read-only audit of Chromium-family browsers (Chrome, Edge, Brave, Vivaldi, Opera) and Firefox
/// to detect when browser-level Secure DNS silently bypasses Windows DNS or Split-DNS.
pub fn audit_installed_browsers() -> Vec<BrowserDnsFinding> {
    let mut findings = Vec::new();
    let local_app_data = std::env::var("LOCALAPPDATA").ok().map(PathBuf::from);
    let roaming_app_data = std::env::var("APPDATA").ok().map(PathBuf::from);

    let chromium_specs: &[(&str, &str, &str)] = &[
        ("Google Chrome", r"Google\Chrome\User Data\Local State", r"Software\Policies\Google\Chrome"),
        ("Microsoft Edge", r"Microsoft\Edge\User Data\Local State", r"Software\Policies\Microsoft\Edge"),
        ("Brave", r"BraveSoftware\Brave-Browser\User Data\Local State", r"Software\Policies\BraveSoftware\Brave"),
        ("Vivaldi", r"Vivaldi\User Data\Local State", r"Software\Policies\Vivaldi"),
    ];

    if let Some(ref local) = local_app_data {
        for &(name, rel_path, policy_subkey) in chromium_specs {
            let path = local.join(rel_path);
            let policy = read_chromium_policy(policy_subkey);
            if let Some((mode_str, tpl)) = policy {
                let (mode, bypass) = classify_chromium_mode(&mode_str);
                findings.push(BrowserDnsFinding {
                    browser: name.to_string(),
                    mode: BrowserDnsMode::PolicyEnforced,
                    bypasses_system_dns: bypass,
                    doh_template: tpl.clone(),
                    detail_en: format!("Managed by Windows policy (DnsOverHttpsMode={mode_str}, {:?})", mode),
                    detail_ru: format!("Задано политикой Windows (DnsOverHttpsMode={mode_str})"),
                });
                continue;
            }
            if path.exists() {
                findings.push(parse_chromium_local_state(name, &path));
            }
        }
    }

    if let Some(ref roaming) = roaming_app_data {
        let opera = roaming.join(r"Opera Software\Opera Stable\Local State");
        if opera.exists() {
            findings.push(parse_chromium_local_state("Opera", &opera));
        }
        let ff_dir = roaming.join(r"Mozilla\Firefox");
        if ff_dir.exists() {
            findings.push(audit_firefox(&ff_dir));
        }
    }

    findings
}

fn read_chromium_policy(subkey: &str) -> Option<(String, Option<String>)> {
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        if let Ok(key) = RegKey::predef(root).open_subkey(subkey)
            && let Ok(mode) = key.get_value::<String, _>("DnsOverHttpsMode")
        {
            let tpl = key.get_value::<String, _>("DnsOverHttpsTemplates").ok();
            return Some((mode, tpl));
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
                browser: browser.to_string(),
                mode: BrowserDnsMode::SystemDefault,
                bypasses_system_dns: false,
                doh_template: None,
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
            browser: browser.to_string(),
            mode: BrowserDnsMode::SystemDefault,
            bypasses_system_dns: false,
            doh_template: None,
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
        browser: browser.to_string(),
        mode,
        bypasses_system_dns: bypass,
        doh_template: templates,
        detail_en,
        detail_ru,
    }
}

fn audit_firefox(ff_dir: &Path) -> BrowserDnsFinding {
    let profiles_dir = ff_dir.join("Profiles");
    if let Ok(entries) = fs::read_dir(&profiles_dir) {
        for entry in entries.flatten() {
            let prefs = entry.path().join("prefs.js");
            if prefs.exists()
                && let Ok(content) = fs::read_to_string(&prefs)
            {
                return parse_firefox_prefs_str(&content);
            }
        }
    }
    BrowserDnsFinding {
        browser: "Mozilla Firefox".to_string(),
        mode: BrowserDnsMode::SystemDefault,
        bypasses_system_dns: false,
        doh_template: None,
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
            browser: "Mozilla Firefox".to_string(),
            mode: BrowserDnsMode::Disabled,
            bypasses_system_dns: false,
            doh_template: trr_uri,
            detail_en: "Firefox DoH (TRR mode 5) is explicitly OFF — follows Windows DNS.".to_string(),
            detail_ru: "DoH в Firefox (TRR=5) отключён — используется системный DNS Windows.".to_string(),
        },
        Some(2) | Some(3) => BrowserDnsFinding {
            browser: "Mozilla Firefox".to_string(),
            mode: BrowserDnsMode::CustomSecure,
            bypasses_system_dns: true,
            doh_template: trr_uri.clone(),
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
            browser: "Mozilla Firefox".to_string(),
            mode: BrowserDnsMode::SystemDefault,
            bypasses_system_dns: false,
            doh_template: trr_uri,
            detail_en: "Firefox uses default DNS configuration.".to_string(),
            detail_ru: "Firefox использует стандартные настройки DNS.".to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chromium_custom_and_disabled_doh() {
        let f1 = parse_chromium_local_state_str(
            "Google Chrome",
            r#"{"dns_over_https":{"mode":"secure","templates":"https://dns.google/dns-query"}}"#,
        );
        assert_eq!(f1.mode, BrowserDnsMode::CustomSecure);
        assert!(f1.bypasses_system_dns);
        assert_eq!(f1.doh_template.as_deref(), Some("https://dns.google/dns-query"));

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
}
