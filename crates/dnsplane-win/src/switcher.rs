use crate::adapters::inspect_network_overview;
use crate::doh::{
    clear_doh_family, configure_win11_doh_server, flush_dns_cache, inspect_doh_summary,
};
use crate::nrpt::{audit_nrpt_rules, clean_flagged_nrpt_rules, restore_nrpt_rules};
use crate::validation::{validate_adapter_name, validate_ip_for_family};
use anyhow::{Context, Result, bail};
use chrono::Utc;
use dnsplane_core::model::{AdapterDnsSnapshot, BackupSnapshot, ResolverProfile, TargetMode};
use dnsplane_core::store::ConfigStore;
use dnsplane_probe::BootstrapResolver;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::os::windows::process::CommandExt;
use std::process::Command;
use url::Url;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyRequest {
    pub profile: ResolverProfile,
    pub target_mode: TargetMode,
    pub encrypted_only: bool,
    pub enable_ipv6: bool,
    pub clean_nrpt: bool,
    pub dry_run: bool,
    /// Optional override for local split-DNS loopback IP (e.g. "127.0.0.53").
    pub override_loopback_ipv4: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyActionPlan {
    pub adapter_name: String,
    pub interface_guid: String,
    pub is_vpn: bool,
    pub previous_ipv4: Vec<String>,
    pub target_ipv4: Vec<String>,
    pub target_ipv6: Vec<String>,
    pub doh_template: Option<String>,
    pub doh_flags: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyOutcome {
    pub success: bool,
    pub dry_run: bool,
    pub backup_id: Option<String>,
    pub nrpt_cleaned: usize,
    pub actions: Vec<ApplyActionPlan>,
    pub warnings: Vec<String>,
    pub error: Option<String>,
}

/// Returns true if an adapter currently points at DNSPlane's local Split-DNS loopback proxy
/// (`127.0.0.53..55`, `127.0.0.1`, or `::1`).
pub fn adapter_uses_local_proxy_dns(adapter: &AdapterDnsSnapshot) -> bool {
    let has_loopback_v4 = adapter.ipv4_dns.iter().any(|raw| {
        matches!(
            raw.trim().parse::<Ipv4Addr>(),
            Ok(ip)
                if ip == Ipv4Addr::new(127, 0, 0, 53)
                    || ip == Ipv4Addr::new(127, 0, 0, 54)
                    || ip == Ipv4Addr::new(127, 0, 0, 55)
                    || ip == Ipv4Addr::LOCALHOST
        )
    });
    let has_loopback_v6 = adapter
        .ipv6_dns
        .iter()
        .any(|raw| matches!(raw.trim().parse::<Ipv6Addr>(), Ok(ip) if ip == Ipv6Addr::LOCALHOST));
    has_loopback_v4 || has_loopback_v6
}

/// Selects adapters targeted by Panic Reset: all physical adapters plus any VPN adapter
/// currently pointing at DNSPlane's local loopback proxy (`127.0.0.53..55` / `::1`).
pub fn select_panic_reset_adapters(adapters: &[AdapterDnsSnapshot]) -> Vec<AdapterDnsSnapshot> {
    adapters
        .iter()
        .filter(|a| !a.is_vpn || adapter_uses_local_proxy_dns(a))
        .cloned()
        .collect()
}

/// Returns true when switching to an IPv4-only profile on an IPv6-enabled adapter requires
/// resetting previously configured static IPv6 DNS servers back to DHCP.
pub fn should_reset_ipv6_to_dhcp(adapter: &AdapterDnsSnapshot, target_ipv6: &[String]) -> bool {
    adapter.ipv6_enabled
        && target_ipv6.is_empty()
        && (!adapter.ipv6_dhcp || !adapter.ipv6_dns.is_empty())
}

pub fn select_target_adapters(
    adapters: &[AdapterDnsSnapshot],
    mode: TargetMode,
) -> Vec<AdapterDnsSnapshot> {
    let vpns: Vec<_> = adapters.iter().filter(|a| a.is_vpn).cloned().collect();
    let phys: Vec<_> = adapters.iter().filter(|a| !a.is_vpn).cloned().collect();

    match mode {
        TargetMode::Auto => {
            if !vpns.is_empty() {
                vpns
            } else {
                phys
            }
        }
        TargetMode::Vpn => vpns,
        TargetMode::Physical => phys,
        TargetMode::Both => adapters.to_vec(),
    }
}

/// Applies (or previews in DryRun) IPv4 + IPv6 DNS & Windows 11 DoH templates + per-interface DohFlags.
/// Dynamically resolves fresh bootstrap IPs when `profile.dynamic_bootstrap` is true.
pub async fn execute_apply_request(
    store: &ConfigStore,
    req: &ApplyRequest,
) -> Result<ApplyOutcome> {
    let doh_summary = inspect_doh_summary();
    let overview = inspect_network_overview(&doh_summary.registered_ipv6_ips)?;
    let targets = select_target_adapters(&overview.adapters, req.target_mode);
    if targets.is_empty() {
        bail!(
            "no matching active network adapters found for TargetMode {:?}",
            req.target_mode
        );
    }

    let mut warnings = Vec::new();
    let is_loopback_override = req.override_loopback_ipv4.is_some();

    let target_v4: Vec<String> = if let Some(ref lb) = req.override_loopback_ipv4 {
        vec![lb.clone()]
    } else if req.profile.dynamic_bootstrap {
        let host = Url::parse(&req.profile.doh_url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string));
        if let Some(h) = host {
            let bs = BootstrapResolver::new();
            match bs.resolve_host(&h, &req.profile.ipv4).await {
                Ok(ips) => {
                    let v4s: Vec<String> = ips
                        .into_iter()
                        .filter_map(|ip| match ip {
                            IpAddr::V4(v4) => Some(v4.to_string()),
                            IpAddr::V6(_) => None,
                        })
                        .take(2)
                        .collect();
                    if v4s.is_empty() {
                        req.profile.ipv4.clone()
                    } else {
                        v4s
                    }
                }
                Err(e) => {
                    warnings.push(format!("Dynamic bootstrap fallback to static IPs: {e}"));
                    req.profile.ipv4.clone()
                }
            }
        } else {
            req.profile.ipv4.clone()
        }
    } else {
        req.profile.ipv4.clone()
    };

    if target_v4.is_empty() {
        bail!(
            "resolver '{}' has no valid IPv4 addresses to configure",
            req.profile.id
        );
    }

    if is_loopback_override && !req.enable_ipv6 && targets.iter().any(|a| a.ipv6_enabled) {
        bail!("Active IPv6 adapter requires a listening IPv6 split proxy. Retry startup.");
    }
    let target_v6: Vec<String> = if !req.enable_ipv6 {
        vec![]
    } else if is_loopback_override {
        vec!["::1".into()]
    } else {
        req.profile.ipv6.clone()
    };

    if !is_loopback_override && !overview.windows.supports_native_doh {
        warnings.push(
            "Windows 10 detected: OS-level DoH templates require Windows 11. Use Local Split-DNS Proxy mode for encrypted DoH/DoT."
                .to_string(),
        );
    }
    if target_v6.is_empty() && overview.ipv6_leak.has_leak_risk {
        warnings.push(overview.ipv6_leak.detail_en.clone());
    }

    let doh_flags = if !is_loopback_override && overview.windows.supports_native_doh {
        Some(crate::doh::encode_doh_flags(req.encrypted_only))
    } else {
        None
    };

    let actions: Vec<ApplyActionPlan> = targets
        .iter()
        .map(|a| ApplyActionPlan {
            adapter_name: a.name.clone(),
            interface_guid: a.interface_guid.clone(),
            is_vpn: a.is_vpn,
            previous_ipv4: a.ipv4_dns.clone(),
            target_ipv4: target_v4.clone(),
            target_ipv6: if a.ipv6_enabled {
                target_v6.clone()
            } else {
                vec![]
            },
            doh_template: if is_loopback_override {
                None
            } else {
                Some(req.profile.doh_url.clone())
            },
            doh_flags,
        })
        .collect();

    if req.dry_run {
        return Ok(ApplyOutcome {
            success: true,
            dry_run: true,
            backup_id: None,
            nrpt_cleaned: 0,
            actions,
            warnings,
            error: None,
        });
    }

    // 1. Save atomic pre-change snapshot
    let nrpt_audit = audit_nrpt_rules();
    let label = if is_loopback_override {
        "pre-split-proxy".to_string()
    } else {
        format!("pre-switch-{}", req.profile.id)
    };
    for adapter in &targets {
        if let Err(err) = check_saved_templates(adapter) {
            warnings.push(err.to_string());
        }
    }
    let backup = store.save_backup(BackupSnapshot {
        id: String::new(),
        label,
        created_at: Utc::now(),
        adapters: targets.clone(),
        nrpt_rules: nrpt_audit.rules,
    })?;

    // 2. Apply DNS + DoH per adapter
    for (index, act) in actions.iter().enumerate() {
        let adapter_snapshot = &targets[index];
        let apply = || -> Result<()> {
            set_adapter_dns_netsh(&act.adapter_name, "ipv4", &act.target_ipv4)?;
            clear_doh_family(&act.interface_guid, r"DohInterfaceSettings\Doh")?;
            if !act.target_ipv6.is_empty() {
                set_adapter_dns_netsh(&act.adapter_name, "ipv6", &act.target_ipv6)?;
                clear_doh_family(&act.interface_guid, r"DohInterfaceSettings\Doh6")?;
            } else if adapter_snapshot.ipv6_enabled {
                clear_doh_family(&act.interface_guid, r"DohInterfaceSettings\Doh6")?;
                if should_reset_ipv6_to_dhcp(adapter_snapshot, &act.target_ipv6) {
                    reset_adapter_dns_dhcp(&act.adapter_name, "ipv6")?;
                }
            }
            if let Some(ref tpl) = act.doh_template
                && overview.windows.supports_native_doh
            {
                for ip in &act.target_ipv4 {
                    configure_win11_doh_server(&act.interface_guid, ip, tpl, req.encrypted_only)?;
                }
                for ip6 in &act.target_ipv6 {
                    configure_win11_doh_server(&act.interface_guid, ip6, tpl, req.encrypted_only)?;
                }
            }
            Ok(())
        };
        if let Err(error) = apply() {
            if is_loopback_override {
                let mut rollback = backup.clone();
                rollback.adapters = targets[..=index].to_vec();
                execute_restore_backup_snapshot(&rollback, false).with_context(|| {
                    format!(
                        "Split-DNS setup failed ({error}). Rollback failed. Backup {}",
                        backup.id
                    )
                })?;
            }
            return Err(error.context(format!(
                "Could not apply DNS settings. Backup {}",
                backup.id
            )));
        }
    }

    // 3. Optional NRPT cleanup
    let nrpt_cleaned = if req.clean_nrpt {
        clean_flagged_nrpt_rules()?
    } else {
        0
    };

    let _ = flush_dns_cache();

    Ok(ApplyOutcome {
        success: true,
        dry_run: false,
        backup_id: Some(backup.id),
        nrpt_cleaned,
        actions,
        warnings,
        error: None,
    })
}

/// Panic Reset: restores DHCP DNS on physical adapters (and any VPN adapter pointing at
/// DNSPlane's local loopback proxy) and clears per-interface DoH flags without touching
/// healthy VPN routes or stopping VPN services.
pub fn execute_panic_reset(store: &ConfigStore, dry_run: bool) -> Result<ApplyOutcome> {
    let doh_summary = inspect_doh_summary();
    let overview = inspect_network_overview(&doh_summary.registered_ipv6_ips)?;
    let nrpt_audit = audit_nrpt_rules();

    let reset_adapters = select_panic_reset_adapters(&overview.adapters);
    let actions: Vec<ApplyActionPlan> = reset_adapters
        .iter()
        .map(|a| ApplyActionPlan {
            adapter_name: a.name.clone(),
            interface_guid: a.interface_guid.clone(),
            is_vpn: a.is_vpn,
            previous_ipv4: a.ipv4_dns.clone(),
            target_ipv4: vec!["DHCP".to_string()],
            target_ipv6: vec!["DHCP".to_string()],
            doh_template: None,
            doh_flags: None,
        })
        .collect();

    if dry_run {
        return Ok(ApplyOutcome {
            success: true,
            dry_run: true,
            backup_id: None,
            nrpt_cleaned: 0,
            actions,
            warnings: vec![],
            error: None,
        });
    }

    let mut warnings = Vec::new();
    for adapter in &reset_adapters {
        if let Err(err) = check_saved_templates(adapter) {
            warnings.push(err.to_string());
        }
    }
    let backup = store.save_backup(BackupSnapshot {
        id: String::new(),
        label: "pre-panic-reset".to_string(),
        created_at: Utc::now(),
        adapters: reset_adapters,
        nrpt_rules: nrpt_audit.rules,
    })?;

    for act in &actions {
        reset_adapter_dns_dhcp(&act.adapter_name, "ipv4")?;
        let _ = reset_adapter_dns_dhcp(&act.adapter_name, "ipv6");
        clear_doh_family(&act.interface_guid, "DohInterfaceSettings")?;
    }
    let _ = flush_dns_cache();

    Ok(ApplyOutcome {
        success: true,
        dry_run: false,
        backup_id: Some(backup.id),
        nrpt_cleaned: 0,
        actions,
        warnings,
        error: None,
    })
}

fn check_saved_templates(adapter: &AdapterDnsSnapshot) -> Result<()> {
    if let Some(templates) = &adapter.doh_templates {
        for (ip, &flags) in &adapter.doh_flags {
            if flags == 0 {
                continue;
            }
            if !templates.contains_key(ip) {
                bail!(
                    "Cannot restore the DoH template for {ip} on {}",
                    adapter.name
                );
            }
        }
    }
    Ok(())
}

fn restore_template<'a>(
    adapter: &'a AdapterDnsSnapshot,
    ip: &str,
    registered: &HashMap<&str, &'a str>,
) -> Option<&'a str> {
    match &adapter.doh_templates {
        Some(saved) => saved.get(ip).map(String::as_str),
        None => registered.get(ip).copied(),
    }
}

pub fn execute_restore_backup(
    store: &ConfigStore,
    backup_id: &str,
    restore_nrpt: bool,
) -> Result<ApplyOutcome> {
    let snap = store.load_backup(backup_id)?;
    execute_restore_backup_snapshot(&snap, restore_nrpt)
}

pub fn execute_restore_backup_snapshot(
    snap: &BackupSnapshot,
    restore_nrpt: bool,
) -> Result<ApplyOutcome> {
    let doh_sum = inspect_doh_summary();
    let network = inspect_network_overview(&doh_sum.registered_ipv6_ips)?;
    let active: HashMap<_, _> = network
        .adapters
        .iter()
        .map(|a| (a.interface_guid.to_ascii_lowercase(), a))
        .collect();
    let template_by_ip: HashMap<&str, &str> = doh_sum
        .entries
        .iter()
        .map(|e| (e.server_ip.as_str(), e.template.as_str()))
        .collect();
    let supports_native_doh = crate::adapters::inspect_windows_version().supports_native_doh;

    let mut warnings = Vec::new();
    for adapter in &snap.adapters {
        if !active.contains_key(&adapter.interface_guid.to_ascii_lowercase()) {
            continue;
        }
        if supports_native_doh && adapter.doh_flags.values().any(|&f| f != 0) {
            if let Err(err) = check_saved_templates(adapter) {
                warnings.push(err.to_string());
            }
            if adapter.doh_templates.is_none() {
                warnings.push(format!("Legacy backup for {} has no DoH URLs. Using currently registered templates where available.", adapter.name));
            }
        }
    }
    let mut actions = Vec::new();
    for a in &snap.adapters {
        let Some(current) = active.get(&a.interface_guid.to_ascii_lowercase()) else {
            warnings.push(format!("Skipped disconnected adapter: {}", a.name));
            continue;
        };
        if a.ipv4_dhcp || a.ipv4_dns.is_empty() {
            reset_adapter_dns_dhcp(&current.name, "ipv4")?;
        } else {
            set_adapter_dns_netsh(&current.name, "ipv4", &a.ipv4_dns)?;
        }
        if current.ipv6_enabled {
            if a.ipv6_dhcp || a.ipv6_dns.is_empty() {
                reset_adapter_dns_dhcp(&current.name, "ipv6")?;
            } else {
                set_adapter_dns_netsh(&current.name, "ipv6", &a.ipv6_dns)?;
            }
        }
        clear_doh_family(&current.interface_guid, "DohInterfaceSettings")?;

        let mut restored_tpl: Option<String> = None;
        let mut restored_flags: Option<u64> = None;
        if supports_native_doh && !a.doh_flags.is_empty() {
            for (ip, &flags) in &a.doh_flags {
                if flags == 0 {
                    continue;
                }
                if let Some(tpl) = restore_template(a, ip, &template_by_ip) {
                    crate::doh::configure_interface_doh(&current.interface_guid, ip, tpl, flags)?;
                    if restored_tpl.is_none() {
                        restored_tpl = Some(tpl.to_owned());
                        restored_flags = Some(flags);
                    }
                }
            }
        }

        actions.push(ApplyActionPlan {
            adapter_name: a.name.clone(),
            interface_guid: a.interface_guid.clone(),
            is_vpn: a.is_vpn,
            previous_ipv4: vec![],
            target_ipv4: if a.ipv4_dhcp || a.ipv4_dns.is_empty() {
                vec!["DHCP".to_string()]
            } else {
                a.ipv4_dns.clone()
            },
            target_ipv6: if a.ipv6_dhcp || a.ipv6_dns.is_empty() {
                vec!["DHCP".to_string()]
            } else {
                a.ipv6_dns.clone()
            },
            doh_template: restored_tpl,
            doh_flags: restored_flags,
        });
    }
    if restore_nrpt && !snap.nrpt_rules.is_empty() {
        restore_nrpt_rules(&snap.nrpt_rules)?;
    }
    let _ = flush_dns_cache();

    Ok(ApplyOutcome {
        success: true,
        dry_run: false,
        backup_id: Some(snap.id.clone()),
        nrpt_cleaned: 0,
        actions,
        warnings,
        error: None,
    })
}

fn set_adapter_dns_netsh(adapter_name: &str, family: &str, servers: &[String]) -> Result<()> {
    let adapter_name = validate_adapter_name(adapter_name)?;
    let validated: Vec<String> = servers
        .iter()
        .map(|s| validate_ip_for_family(s, family).map(|ip| ip.to_string()))
        .collect::<Result<Vec<_>>>()?;
    let Some(primary) = validated.first() else {
        return Ok(());
    };
    let out = Command::new("netsh")
        .args([
            "interface",
            family,
            "set",
            "dnsservers",
            &format!("name={adapter_name}"),
            "source=static",
            &format!("address={primary}"),
            "validate=no",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .with_context(|| {
            format!("failed to run netsh set dnsservers ({family}) on {adapter_name}")
        })?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        bail!("netsh set dnsservers failed on '{adapter_name}': {stdout} {stderr}");
    }

    for (idx, secondary) in validated.iter().skip(1).enumerate() {
        let result = Command::new("netsh")
            .args([
                "interface",
                family,
                "add",
                "dnsservers",
                &format!("name={adapter_name}"),
                &format!("address={secondary}"),
                &format!("index={}", idx + 2),
                "validate=no",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if !result.status.success() {
            bail!(
                "Failed to add {family} DNS server {secondary} on {adapter_name}: {}",
                result.status
            );
        }
    }
    Ok(())
}

fn reset_adapter_dns_dhcp(adapter_name: &str, family: &str) -> Result<()> {
    let adapter_name = validate_adapter_name(adapter_name)?;
    if family != "ipv4" && family != "ipv6" {
        bail!("invalid address family '{family}'");
    }
    let out = Command::new("netsh")
        .args([
            "interface",
            family,
            "set",
            "dnsservers",
            &format!("name={adapter_name}"),
            "source=dhcp",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .with_context(|| format!("failed to reset {family} DNS to DHCP on {adapter_name}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        bail!("netsh dhcp reset failed on '{adapter_name}': {stdout} {stderr}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_templates_survive_profile_changes_on_the_same_ip() {
        let ip = "45.90.28.0";
        let previous = "https://dns.nextdns.io/aaaaaa";
        let current = "https://dns.nextdns.io/bbbbbb";
        let legacy = serde_json::json!({
            "interfaceGuid": "adapter", "interfaceIndex": 1, "name": "test", "description": "",
            "isVpn": false, "ipv4Dhcp": false, "ipv4Dns": [ip], "ipv6Dhcp": true, "ipv6Dns": [],
            "dohFlags": {(ip): 9}
        });
        let mut adapter: AdapterDnsSnapshot = serde_json::from_value(legacy).unwrap();
        let registered = HashMap::from([(ip, current)]);
        assert_eq!(restore_template(&adapter, ip, &registered), Some(current));
        adapter.doh_templates = Some(HashMap::from([(ip.into(), previous.into())]));
        let copy = serde_json::from_slice(&serde_json::to_vec(&adapter).unwrap()).unwrap();
        assert_eq!(restore_template(&copy, ip, &registered), Some(previous));
        assert!(check_saved_templates(&copy).is_ok());
        adapter.doh_templates = Some(HashMap::new());
        assert!(check_saved_templates(&adapter).is_err());
    }

    fn sample_adapter(
        name: &str,
        is_vpn: bool,
        ipv4_dns: &[&str],
        ipv6_enabled: bool,
        ipv6_dhcp: bool,
        ipv6_dns: &[&str],
    ) -> AdapterDnsSnapshot {
        AdapterDnsSnapshot {
            interface_guid: "{11111111-2222-3333-4444-555555555555}".to_string(),
            interface_index: 1,
            name: name.to_string(),
            description: String::new(),
            is_vpn,
            ipv4_dhcp: ipv4_dns.is_empty(),
            ipv4_dns: ipv4_dns.iter().map(|s| (*s).to_string()).collect(),
            ipv6_enabled,
            ipv6_dhcp,
            ipv6_dns: ipv6_dns.iter().map(|s| (*s).to_string()).collect(),
            doh_flags: HashMap::new(),
            doh_templates: Some(HashMap::new()),
        }
    }

    #[test]
    fn check_saved_templates_skips_zero_doh_flags() {
        let mut adapter = sample_adapter("Ethernet", false, &["1.1.1.1"], true, true, &[]);
        adapter.doh_flags.insert("1.1.1.1".to_string(), 0);
        adapter.doh_templates = Some(HashMap::new());
        assert!(check_saved_templates(&adapter).is_ok());

        adapter.doh_flags.insert("8.8.8.8".to_string(), 9);
        assert!(check_saved_templates(&adapter).is_err());
    }

    #[test]
    fn select_target_and_panic_reset_adapters_respect_vpn_and_loopback() {
        let phys = sample_adapter("Ethernet", false, &["1.1.1.1"], true, true, &[]);
        let clean_vpn = sample_adapter("WireGuard", true, &["10.8.0.1"], false, true, &[]);
        let proxy_vpn = sample_adapter("AmneziaWG", true, &["127.0.0.53"], true, false, &["::1"]);

        let auto_with_vpn =
            select_target_adapters(&[phys.clone(), clean_vpn.clone()], TargetMode::Auto);
        assert_eq!(auto_with_vpn.len(), 1);
        assert_eq!(auto_with_vpn[0].name, "WireGuard");

        let phys_only =
            select_target_adapters(&[phys.clone(), clean_vpn.clone()], TargetMode::Physical);
        assert_eq!(phys_only.len(), 1);
        assert_eq!(phys_only[0].name, "Ethernet");

        let panic_targets = select_panic_reset_adapters(&[phys, clean_vpn, proxy_vpn]);
        let names: Vec<&str> = panic_targets.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, vec!["Ethernet", "AmneziaWG"]);
    }

    #[test]
    fn ipv6_clearing_detects_static_ipv6_dns_on_ipv4_only_switch() {
        let static_v6 = sample_adapter(
            "Ethernet",
            false,
            &["1.1.1.1"],
            true,
            false,
            &["2606:4700:4700::1111"],
        );
        assert!(should_reset_ipv6_to_dhcp(&static_v6, &[]));
        assert!(!should_reset_ipv6_to_dhcp(
            &static_v6,
            &["2606:4700:4700::1111".to_string()]
        ));

        let dhcp_v6 = sample_adapter("Ethernet", false, &["1.1.1.1"], true, true, &[]);
        assert!(!should_reset_ipv6_to_dhcp(&dhcp_v6, &[]));

        let disabled_v6 = sample_adapter(
            "Ethernet",
            false,
            &["1.1.1.1"],
            false,
            false,
            &["2606:4700:4700::1111"],
        );
        assert!(!should_reset_ipv6_to_dhcp(&disabled_v6, &[]));
    }
}
