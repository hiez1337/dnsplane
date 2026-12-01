use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::process::Command;
use winreg::RegKey;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DOH_WELL_KNOWN_KEY: &str = r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DohWellKnownServers";
const DOH_IFACE_BASE_KEY: &str = r"SYSTEM\CurrentControlSet\Services\Dnscache\InterfaceSpecificParameters";
const DOH_POLICY_KEY: &str = r"SOFTWARE\Policies\Microsoft\Windows NT\DNSClient";

/// Windows 11 Dnscache DohFlags values:
/// 1 = Enable DoH (auto / allow plaintext fallback)
/// 9 (0x1 | 0x8) = Enable DoH, Encrypted Only (no plaintext UDP fallback)
pub const DOH_FLAG_AUTO: u64 = 1;
pub const DOH_FLAG_ENCRYPTED_ONLY: u64 = 9;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DohTemplateEntry {
    pub server_ip: String,
    pub template: String,
    pub is_ipv6: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DohStatusSummary {
    pub ipv4_templates: usize,
    pub ipv6_templates: usize,
    pub enterprise_doh_policy: Option<u32>,
    pub registered_ipv6_ips: Vec<String>,
    pub entries: Vec<DohTemplateEntry>,
}

pub fn encode_doh_flags(encrypted_only: bool) -> u64 {
    if encrypted_only {
        DOH_FLAG_ENCRYPTED_ONLY
    } else {
        DOH_FLAG_AUTO
    }
}

pub fn inspect_doh_summary() -> DohStatusSummary {
    let mut entries = Vec::new();
    let mut ipv4_templates = 0usize;
    let mut ipv6_templates = 0usize;
    let mut registered_ipv6_ips = Vec::new();

    if let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(DOH_WELL_KNOWN_KEY, KEY_READ) {
        for sub_name in root.enum_keys().flatten() {
            if let Ok(sub) = root.open_subkey_with_flags(&sub_name, KEY_READ) {
                let template: String = sub.get_value("Template").unwrap_or_default();
                let is_ipv6 = sub_name.contains(':');
                if is_ipv6 {
                    ipv6_templates += 1;
                    registered_ipv6_ips.push(sub_name.clone());
                } else {
                    ipv4_templates += 1;
                }
                entries.push(DohTemplateEntry {
                    server_ip: sub_name,
                    template,
                    is_ipv6,
                });
            }
        }
    }

    let enterprise_doh_policy = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(DOH_POLICY_KEY, KEY_READ)
        .ok()
        .and_then(|k| k.get_value::<u32, _>("DoHPolicy").ok());

    DohStatusSummary {
        ipv4_templates,
        ipv6_templates,
        enterprise_doh_policy,
        registered_ipv6_ips,
        entries,
    }
}

pub fn read_interface_doh_flags(interface_guid: &str) -> HashMap<String, u64> {
    let mut map = HashMap::new();
    for family in ["Doh", "Doh6"] {
        let path = format!(r"{DOH_IFACE_BASE_KEY}\{interface_guid}\DohInterfaceSettings\{family}");
        if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(&path, KEY_READ) {
            for ip in key.enum_keys().flatten() {
                if let Ok(sub) = key.open_subkey_with_flags(&ip, KEY_READ)
                    && let Ok(flags) = sub.get_value::<u64, _>("DohFlags")
                {
                    map.insert(ip, flags);
                }
            }
        }
    }
    map
}

/// Registers a Windows 11 DoH server template globally (netsh dns + registry fallback) and sets
/// per-interface DohInterfaceSettings\Doh|Doh6\DohFlags so Windows actually enforces encryption.
pub fn configure_win11_doh_server(
    interface_guid: &str,
    server_ip: &str,
    doh_template: &str,
    encrypted_only: bool,
) -> Result<()> {
    let fallback_arg = if encrypted_only { "udpfallback=no" } else { "udpfallback=yes" };
    // Register global template cleanly via netsh dns (fall back to `set encryption` if already registered).
    let add_out = Command::new("netsh")
        .args([
            "dns",
            "add",
            "encryption",
            &format!("server={server_ip}"),
            &format!("dohtemplate={doh_template}"),
            "autoupgrade=yes",
            fallback_arg,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if !add_out.as_ref().is_ok_and(|o| o.status.success()) {
        let _ = Command::new("netsh")
            .args([
                "dns",
                "set",
                "encryption",
                &format!("server={server_ip}"),
                &format!("dohtemplate={doh_template}"),
                "autoupgrade=yes",
                fallback_arg,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }

    // Ensure WellKnownServers registry key exists as well.
    let wk_path = format!(r"{DOH_WELL_KNOWN_KEY}\{server_ip}");
    if let Ok((key, _)) = RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey(&wk_path) {
        let _ = key.set_value("Template", &doh_template);
    }

    // Enforce per-interface DohFlags (REG_QWORD: 1 = Auto, 9 = Encrypted Only).
    let family = if server_ip.contains(':') { "Doh6" } else { "Doh" };
    let if_path = format!(
        r"{DOH_IFACE_BASE_KEY}\{interface_guid}\DohInterfaceSettings\{family}\{server_ip}"
    );
    let (if_key, _) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .create_subkey(&if_path)
        .with_context(|| format!("failed to write DohInterfaceSettings for {server_ip}"))?;
    let flags = encode_doh_flags(encrypted_only);
    if_key.set_value("DohFlags", &flags)?;
    if_key.set_value("DohTemplate", &doh_template)?;

    Ok(())
}

pub fn clear_interface_doh_flags(interface_guid: &str) {
    let base = format!(r"{DOH_IFACE_BASE_KEY}\{interface_guid}");
    if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(&base, KEY_WRITE) {
        let _ = key.delete_subkey_all("DohInterfaceSettings");
    }
}

/// Calls Windows native `dnsapi.dll::DnsFlushResolverCache` directly via FFI (zero shell spawn).
pub fn flush_dns_cache() -> Result<()> {
    #[link(name = "dnsapi")]
    unsafe extern "system" {
        fn DnsFlushResolverCache() -> i32;
    }

    let ok = unsafe { DnsFlushResolverCache() };
    if ok != 0 {
        return Ok(());
    }
    // Fallback to ipconfig /flushdns if dnsapi returns 0.
    let status = Command::new("ipconfig")
        .arg("/flushdns")
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .context("failed to invoke ipconfig /flushdns")?;
    if !status.success() {
        anyhow::bail!("ipconfig /flushdns exited with {status}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_doh_flags_correctly() {
        assert_eq!(encode_doh_flags(false), 1);
        assert_eq!(encode_doh_flags(true), 9);
    }
}
