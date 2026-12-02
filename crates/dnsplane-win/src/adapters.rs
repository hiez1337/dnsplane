use anyhow::{Result, bail};
use dnsplane_core::model::AdapterDnsSnapshot;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_NO_DATA, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_INCLUDE_PREFIX, GetAdaptersAddresses,
    IP_ADAPTER_ADDRESSES_LH,
};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR_IN, SOCKADDR_IN6,
};
use winreg::RegKey;
use winreg::enums::HKEY_LOCAL_MACHINE;

const IGNORED_KEYWORDS: &[&str] = &[
    "vethernet",
    "hyper-v",
    "wsl",
    "docker",
    "vmware",
    "virtualbox",
    "vbox",
    "loopback",
    "bluetooth",
    "teredo",
    "isatap",
    "6to4",
    "kernel debug",
    "npcap",
    "miniport",
];

const VPN_KEYWORDS: &[&str] = &[
    "wintun",
    "sing-tun",
    "singbox",
    "wireguard",
    "openvpn",
    "tap-windows",
    "tap-win",
    "utun",
    "tun",
    "amnezia",
    "nekoray",
    "nekobox",
    "hiddify",
    "v2ray",
    "xray",
    "clash",
    "mihomo",
    "outline",
    "cloudflarewarp",
    "warp",
    "proton",
    "tailscale",
    "nordlynx",
    "mullvad",
    "zerotier",
    "vpn",
    "ikev2",
    "sstp",
    "l2tp",
    "anyconnect",
    "globalprotect",
    "fortinet",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsVersionInfo {
    pub product_name: String,
    pub display_version: String,
    pub build_number: u32,
    pub supports_native_doh: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VpnSummary {
    pub active: bool,
    pub adapters: Vec<String>,
    pub port53_hijack_likely: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ipv6LeakStatus {
    pub has_leak_risk: bool,
    pub exposed_ipv6_dns: Vec<String>,
    pub detail_en: String,
    pub detail_ru: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkOverview {
    pub windows: WindowsVersionInfo,
    pub is_elevated: bool,
    pub vpn: VpnSummary,
    pub ipv6_leak: Ipv6LeakStatus,
    pub adapters: Vec<AdapterDnsSnapshot>,
    pub default_gateway_ipv4: Option<String>,
}

pub fn inspect_windows_version() -> WindowsVersionInfo {
    let reg = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let (product_name, display_version, build_number) = match reg {
        Ok(k) => {
            let prod: String = k
                .get_value("ProductName")
                .unwrap_or_else(|_| "Windows".to_string());
            let disp: String = k
                .get_value("DisplayVersion")
                .or_else(|_| k.get_value("ReleaseId"))
                .unwrap_or_default();
            let build: u32 = k
                .get_value::<String, _>("CurrentBuildNumber")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let normalized = if build >= 22000 && prod.contains("Windows 10") {
                prod.replace("Windows 10", "Windows 11")
            } else {
                prod
            };
            (normalized, disp, build)
        }
        Err(_) => ("Windows".to_string(), String::new(), 0),
    };

    WindowsVersionInfo {
        product_name,
        display_version,
        build_number,
        supports_native_doh: build_number >= 22000,
    }
}

pub fn classify_adapter_should_ignore(name: &str, description: &str) -> bool {
    let combined = format!(
        "{} {}",
        name.to_ascii_lowercase(),
        description.to_ascii_lowercase()
    );
    IGNORED_KEYWORDS.iter().any(|kw| combined.contains(kw))
}

pub fn classify_adapter_is_vpn(name: &str, description: &str, if_type: u32) -> bool {
    // IANA IF_TYPE_TUNNEL = 131, IF_TYPE_PPP = 23, IF_TYPE_PROP_VIRTUAL = 53
    if matches!(if_type, 23 | 53 | 131) {
        return true;
    }
    let combined = format!(
        "{} {}",
        name.to_ascii_lowercase(),
        description.to_ascii_lowercase()
    );
    VPN_KEYWORDS.iter().any(|kw| combined.contains(kw))
}

pub fn detect_ipv6_leak(
    adapters: &[AdapterDnsSnapshot],
    doh_known_v6: &[String],
) -> Ipv6LeakStatus {
    let mut exposed = Vec::new();
    for a in adapters {
        for v6 in &a.ipv6_dns {
            let is_loopback = v6 == "::1";
            let has_doh_flag = a.doh_flags.get(v6).copied().unwrap_or(0) > 0;
            let parsed_v6 = v6.parse::<Ipv6Addr>().ok();
            let is_known_doh = doh_known_v6.iter().any(|k| {
                k.eq_ignore_ascii_case(v6)
                    || parsed_v6.is_some() && k.parse::<Ipv6Addr>().ok() == parsed_v6
            });
            if !is_loopback && !has_doh_flag && !is_known_doh && !exposed.contains(v6) {
                exposed.push(v6.clone());
            }
        }
    }

    if exposed.is_empty() {
        Ipv6LeakStatus {
            has_leak_risk: false,
            exposed_ipv6_dns: vec![],
            detail_en: "No unencrypted IPv6 DNS servers detected on active adapters.".to_string(),
            detail_ru: "Незашифрованные IPv6 DNS-серверы на активных адаптерах не обнаружены."
                .to_string(),
        }
    } else {
        Ipv6LeakStatus {
            has_leak_risk: true,
            exposed_ipv6_dns: exposed.clone(),
            detail_en: format!(
                "Active unencrypted IPv6 DNS ({}) may bypass IPv4-only DoH or Smart-DNS.",
                exposed.join(", ")
            ),
            detail_ru: format!(
                "Активный незашифрованный IPv6 DNS ({}) может обходить IPv4 DoH и Smart-DNS.",
                exposed.join(", ")
            ),
        }
    }
}

pub fn inspect_network_overview(doh_known_v6: &[String]) -> Result<NetworkOverview> {
    let (adapters, default_gw) = enumerate_active_adapters()?;
    let vpn_adapters: Vec<String> = adapters
        .iter()
        .filter(|a| a.is_vpn)
        .map(|a| a.name.clone())
        .collect();
    let port53_hijack_likely = adapters.iter().any(|a| {
        if !a.is_vpn {
            return false;
        }
        let low = format!(
            "{} {}",
            a.name.to_ascii_lowercase(),
            a.description.to_ascii_lowercase()
        );
        low.contains("sing")
            || low.contains("tun")
            || low.contains("wintun")
            || low.contains("clash")
            || low.contains("hiddify")
    });
    let ipv6_leak = detect_ipv6_leak(&adapters, doh_known_v6);

    Ok(NetworkOverview {
        windows: inspect_windows_version(),
        is_elevated: crate::elevation::is_elevated(),
        vpn: VpnSummary {
            active: !vpn_adapters.is_empty(),
            adapters: vpn_adapters,
            port53_hijack_likely,
        },
        ipv6_leak,
        adapters,
        default_gateway_ipv4: default_gw,
    })
}

fn enumerate_active_adapters() -> Result<(Vec<AdapterDnsSnapshot>, Option<String>)> {
    let flags = GAA_FLAG_INCLUDE_PREFIX | GAA_FLAG_INCLUDE_GATEWAYS;
    let mut size: u32 = 32 * 1024;
    let mut buf: Vec<u64> = vec![0u64; (size as usize).div_ceil(std::mem::size_of::<u64>())];
    let mut last_ret = ERROR_BUFFER_OVERFLOW;

    for _ in 0..4 {
        size = (buf.len() * std::mem::size_of::<u64>()) as u32;
        last_ret = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC as u32,
                flags,
                std::ptr::null_mut(),
                buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
                &mut size,
            )
        };
        if last_ret == ERROR_BUFFER_OVERFLOW {
            buf.resize((size as usize).div_ceil(std::mem::size_of::<u64>()), 0);
            continue;
        }
        if last_ret == ERROR_NO_DATA {
            return Ok((Vec::new(), None));
        }
        if last_ret != NO_ERROR {
            bail!("GetAdaptersAddresses failed with Win32 error {last_ret}");
        }
        break;
    }
    if last_ret != NO_ERROR {
        bail!("GetAdaptersAddresses buffer overflow persisted (Win32 error {last_ret})");
    }

    let mut out = Vec::new();
    let mut default_gw_v4: Option<String> = None;

    let mut cur = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while !cur.is_null() {
        let a = unsafe { &*cur };
        if a.OperStatus == IfOperStatusUp {
            let guid = unsafe { cstr_to_string(a.AdapterName) };
            let name = unsafe { pwstr_to_string(a.FriendlyName) };
            let description = unsafe { pwstr_to_string(a.Description) };
            let if_index = unsafe { a.Anonymous1.Anonymous.IfIndex };

            if !classify_adapter_should_ignore(&name, &description) {
                let is_vpn = classify_adapter_is_vpn(&name, &description, a.IfType);
                let mut ipv4_dns = Vec::new();
                let mut ipv6_dns = Vec::new();

                let mut dns_ptr = a.FirstDnsServerAddress;
                while !dns_ptr.is_null() {
                    let dns = unsafe { &*dns_ptr };
                    if !dns.Address.lpSockaddr.is_null() {
                        let sa = unsafe { &*dns.Address.lpSockaddr };
                        if sa.sa_family == AF_INET {
                            let sin = unsafe { &*(dns.Address.lpSockaddr as *const SOCKADDR_IN) };
                            let ip =
                                Ipv4Addr::from(u32::from_be(unsafe { sin.sin_addr.S_un.S_addr }));
                            ipv4_dns.push(ip.to_string());
                        } else if sa.sa_family == AF_INET6 {
                            let sin6 = unsafe { &*(dns.Address.lpSockaddr as *const SOCKADDR_IN6) };
                            let octets = unsafe { sin6.sin6_addr.u.Byte };
                            let ip = Ipv6Addr::from(octets);
                            // Ignore site-local fec0:0:0:ffff:: Windows unconfigured placeholders
                            if !ip.to_string().starts_with("fec0:0:0:ffff::") {
                                ipv6_dns.push(ip.to_string());
                            }
                        }
                    }
                    dns_ptr = dns.Next;
                }

                if default_gw_v4.is_none() && !is_vpn {
                    let mut gw_ptr = a.FirstGatewayAddress;
                    while !gw_ptr.is_null() {
                        let gw = unsafe { &*gw_ptr };
                        if !gw.Address.lpSockaddr.is_null() {
                            let sa = unsafe { &*gw.Address.lpSockaddr };
                            if sa.sa_family == AF_INET {
                                let sin =
                                    unsafe { &*(gw.Address.lpSockaddr as *const SOCKADDR_IN) };
                                let ip = Ipv4Addr::from(u32::from_be(unsafe {
                                    sin.sin_addr.S_un.S_addr
                                }));
                                if !ip.is_unspecified() {
                                    default_gw_v4 = Some(ip.to_string());
                                    break;
                                }
                            }
                        }
                        gw_ptr = gw.Next;
                    }
                }

                let (ipv4_dhcp, ipv6_dhcp) = read_adapter_dhcp_dns_state(&guid);
                let (doh_flags, templates) = crate::doh::read_interface_doh_settings(&guid);

                out.push(AdapterDnsSnapshot {
                    interface_guid: guid,
                    interface_index: if_index,
                    name,
                    description,
                    is_vpn,
                    ipv4_dhcp,
                    ipv4_dns,
                    ipv6_enabled: unsafe { a.Anonymous2.Flags }
                        & windows_sys::Win32::NetworkManagement::IpHelper::IP_ADAPTER_IPV6_ENABLED
                        != 0,
                    ipv6_dhcp,
                    ipv6_dns,
                    doh_flags,
                    doh_templates: Some(templates),
                });
            }
        }
        cur = a.Next;
    }

    // Sort VPN adapters first, then by interface index.
    out.sort_by(|a, b| {
        b.is_vpn
            .cmp(&a.is_vpn)
            .then_with(|| a.interface_index.cmp(&b.interface_index))
    });
    Ok((out, default_gw_v4))
}

fn read_adapter_dhcp_dns_state(guid: &str) -> (bool, bool) {
    let v4_path = format!(r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{guid}");
    let v4_static = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(&v4_path)
        .ok()
        .and_then(|k| k.get_value::<String, _>("NameServer").ok())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);

    let v6_path = format!(r"SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters\Interfaces\{guid}");
    let v6_static = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(&v6_path)
        .ok()
        .and_then(|k| k.get_value::<String, _>("NameServer").ok())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);

    (!v4_static, !v6_static)
}

unsafe fn cstr_to_string(ptr: *const u8) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
        if len > 512 {
            break;
        }
    }
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(ptr, len) }).into_owned()
}

unsafe fn pwstr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while unsafe { *ptr.add(len) } != 0 {
        len += 1;
        if len > 512 {
            break;
        }
    }
    OsString::from_wide(unsafe { std::slice::from_raw_parts(ptr, len) })
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn classifies_vpn_and_ignores_hypervisors() {
        assert!(classify_adapter_should_ignore(
            "vEthernet (WSL)",
            "Hyper-V Virtual Ethernet"
        ));
        assert!(classify_adapter_should_ignore(
            "Ethernet 3",
            "VirtualBox Host-Only Ethernet"
        ));
        assert!(!classify_adapter_should_ignore(
            "Ethernet",
            "Realtek PCIe GbE Family Controller"
        ));

        assert!(classify_adapter_is_vpn("wg0", "WireGuard Tunnel", 53));
        assert!(classify_adapter_is_vpn(
            "sing-tun",
            "Wintun Userspace Tunnel",
            53
        ));
        assert!(classify_adapter_is_vpn("AmneziaVPN", "AmneziaWG Tunnel", 1));
        assert!(!classify_adapter_is_vpn(
            "Wi-Fi",
            "Intel(R) Wi-Fi 6E AX211",
            71
        ));
    }

    #[test]
    fn detects_unencrypted_ipv6_dns_leak() {
        let snap = AdapterDnsSnapshot {
            interface_guid: "{TEST}".to_string(),
            interface_index: 10,
            name: "Ethernet".to_string(),
            description: "Realtek".to_string(),
            is_vpn: false,
            ipv4_dhcp: false,
            ipv4_dns: vec!["37.221.93.128".to_string()],
            ipv6_enabled: true,
            ipv6_dhcp: true,
            ipv6_dns: vec!["2001:db8::53".to_string()],
            doh_flags: HashMap::new(),
            doh_templates: None,
        };
        let leak = detect_ipv6_leak(&[snap], &[]);
        assert!(leak.has_leak_risk);
        assert_eq!(leak.exposed_ipv6_dns, vec!["2001:db8::53"]);
    }

    #[test]
    fn matches_non_canonical_known_ipv6_doh_entries() {
        let snap = AdapterDnsSnapshot {
            interface_guid: "{TEST}".to_string(),
            interface_index: 10,
            name: "Ethernet".to_string(),
            description: "Realtek".to_string(),
            is_vpn: false,
            ipv4_dhcp: false,
            ipv4_dns: vec!["77.88.8.1".to_string()],
            ipv6_enabled: true,
            ipv6_dhcp: false,
            ipv6_dns: vec!["2a02:6b8::feed:ff".to_string()],
            doh_flags: HashMap::new(),
            doh_templates: None,
        };
        let leak = detect_ipv6_leak(&[snap], &["2a02:6b8::feed:0ff".to_string()]);
        assert!(!leak.has_leak_risk);
        assert!(leak.exposed_ipv6_dns.is_empty());
    }
}
