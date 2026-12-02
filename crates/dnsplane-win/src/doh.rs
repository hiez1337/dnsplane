use crate::validation::{validate_doh_template, validate_interface_guid, validate_ip_addr};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::process::Command;
use winreg::RegKey;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DOH_WELL_KNOWN_KEY: &str =
    r"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DohWellKnownServers";
const DOH_IFACE_BASE_KEY: &str =
    r"SYSTEM\CurrentControlSet\Services\Dnscache\InterfaceSpecificParameters";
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

    if let Ok(root) =
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(DOH_WELL_KNOWN_KEY, KEY_READ)
    {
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

pub(crate) fn read_interface_doh_settings(
    interface_guid: &str,
) -> (HashMap<String, u64>, HashMap<String, String>) {
    let mut flags_by_ip = HashMap::new();
    let mut templates = HashMap::new();
    if validate_interface_guid(interface_guid).is_err() {
        return (flags_by_ip, templates);
    }
    for family in ["Doh", "Doh6"] {
        let path = format!(r"{DOH_IFACE_BASE_KEY}\{interface_guid}\DohInterfaceSettings\{family}");
        if let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(&path, KEY_READ)
        {
            for ip in key.enum_keys().flatten() {
                if let Ok(sub) = key.open_subkey_with_flags(&ip, KEY_READ)
                    && let Ok(flags) = sub.get_value::<u64, _>("DohFlags")
                {
                    if flags == 0 {
                        continue;
                    }
                    let template = sub
                        .get_value::<String, _>("DohTemplate")
                        .ok()
                        .filter(|url| !url.is_empty())
                        .or_else(|| {
                            let path = format!(r"{DOH_WELL_KNOWN_KEY}\{ip}");
                            RegKey::predef(HKEY_LOCAL_MACHINE)
                                .open_subkey(path)
                                .ok()?
                                .get_value::<String, _>("Template")
                                .ok()
                        });
                    let ip = ip
                        .parse::<std::net::IpAddr>()
                        .map(|addr| addr.to_string())
                        .unwrap_or(ip);
                    if let Some(url) = template.filter(|url| !url.is_empty()) {
                        templates.insert(ip.clone(), url);
                    }
                    flags_by_ip.insert(ip, flags);
                }
            }
        }
    }
    (flags_by_ip, templates)
}

/// Registers a Windows 11 DoH server template globally (netsh dns + registry fallback) and sets
/// per-interface DohInterfaceSettings\Doh|Doh6\DohFlags so Windows actually enforces encryption.
pub fn configure_win11_doh_server(
    interface_guid: &str,
    server_ip: &str,
    doh_template: &str,
    encrypted_only: bool,
) -> Result<()> {
    configure_interface_doh(
        interface_guid,
        server_ip,
        doh_template,
        encode_doh_flags(encrypted_only),
    )
}

pub(crate) fn configure_interface_doh(
    interface_guid: &str,
    server_ip: &str,
    doh_template: &str,
    flags: u64,
) -> Result<()> {
    let interface_guid = validate_interface_guid(interface_guid)?;
    let parsed_ip = validate_ip_addr(server_ip)?;
    let server_ip = parsed_ip.to_string();
    let doh_template = validate_doh_template(doh_template)?;

    let fallback_arg = if flags & 8 != 0 {
        "udpfallback=no"
    } else {
        "udpfallback=yes"
    };
    // Register global template cleanly via netsh dns (fall back to `set encryption` if already registered).
    let add_out = Command::new("netsh")
        .args([
            "dnsclient",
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
        let update = Command::new("netsh")
            .args([
                "dnsclient",
                "set",
                "encryption",
                &format!("server={server_ip}"),
                &format!("dohtemplate={doh_template}"),
                "autoupgrade=yes",
                fallback_arg,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .context("failed to run netsh dnsclient set encryption")?;
        anyhow::ensure!(
            update.status.success(),
            "Could not register DoH settings for {server_ip}: {}",
            update.status
        );
    }

    // Ensure WellKnownServers registry key exists as well.
    let wk_path = format!(r"{DOH_WELL_KNOWN_KEY}\{server_ip}");
    let (key, _) = RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey(&wk_path)?;
    key.set_value("Template", &doh_template)?;

    // Enforce per-interface DohFlags (REG_QWORD: 1 = Auto, 9 = Encrypted Only).
    let family = if parsed_ip.is_ipv6() { "Doh6" } else { "Doh" };
    let if_path =
        format!(r"{DOH_IFACE_BASE_KEY}\{interface_guid}\DohInterfaceSettings\{family}\{server_ip}");
    let (if_key, _) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .create_subkey(&if_path)
        .with_context(|| format!("failed to write DohInterfaceSettings for {server_ip}"))?;
    if_key.set_value("DohFlags", &flags)?;
    if_key.set_value("DohTemplate", &doh_template)?;

    Ok(())
}

pub(crate) fn clear_doh_family(interface_guid: &str, subkey: &str) -> Result<()> {
    let interface_guid = validate_interface_guid(interface_guid)?;
    if !matches!(
        subkey,
        "DohInterfaceSettings" | r"DohInterfaceSettings\Doh" | r"DohInterfaceSettings\Doh6"
    ) {
        bail!("invalid DoH subkey '{subkey}'");
    }
    let base = format!(r"{DOH_IFACE_BASE_KEY}\{interface_guid}");
    let result = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(
            &base,
            KEY_READ | KEY_WRITE | windows_sys::Win32::Storage::FileSystem::DELETE,
        )
        .and_then(|key| key.delete_subkey_all(subkey));
    match result {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).context("Could not clear interface DoH settings"),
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
