use crate::adapters::inspect_network_overview;
use crate::doh::{clear_interface_doh_flags, configure_win11_doh_server, flush_dns_cache, inspect_doh_summary};
use crate::nrpt::{audit_nrpt_rules, clean_flagged_nrpt_rules, restore_nrpt_rules};
use anyhow::{Context, Result, bail};
use chrono::Utc;
use dnsplane_core::model::{AdapterDnsSnapshot, BackupSnapshot, ResolverProfile, TargetMode};
use dnsplane_core::store::ConfigStore;
use dnsplane_probe::BootstrapResolver;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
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
pub async fn execute_apply_request(store: &ConfigStore, req: &ApplyRequest) -> Result<ApplyOutcome> {
    let doh_summary = inspect_doh_summary();
    let overview = inspect_network_overview(&doh_summary.registered_ipv6_ips)?;
    let targets = select_target_adapters(&overview.adapters, req.target_mode);
    if targets.is_empty() {
        bail!("no matching active network adapters found for TargetMode {:?}", req.target_mode);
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
        bail!("resolver '{}' has no valid IPv4 addresses to configure", req.profile.id);
    }

    let target_v6: Vec<String> = if is_loopback_override || !req.enable_ipv6 {
        vec![]
    } else {
        req.profile.ipv6.clone()
    };

    if !is_loopback_override && !overview.windows.supports_native_doh {
        warnings.push(
            "Windows 10 detected: OS-level DoH templates require Windows 11. Use Local Split-DNS Proxy mode for encrypted DoH/DoT."
                .to_string(),
        );
    }
    if target_v6.is_empty() && overview.ipv6_leak.has_leak_risk && !is_loopback_override {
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
            target_ipv6: target_v6.clone(),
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
    let backup = store.save_backup(BackupSnapshot {
        id: String::new(),
        label,
        created_at: Utc::now(),
        adapters: overview.adapters.clone(),
        nrpt_rules: nrpt_audit.rules,
    })?;

    // 2. Apply DNS + DoH per adapter
    let adapter_static_v6: HashMap<&str, bool> = targets
        .iter()
        .map(|a| (a.interface_guid.as_str(), !a.ipv6_dhcp))
        .collect();

    for act in &actions {
        clear_interface_doh_flags(&act.interface_guid);
        set_adapter_dns_netsh(&act.adapter_name, "ipv4", &act.target_ipv4)?;
        if !act.target_ipv6.is_empty() {
            let _ = set_adapter_dns_netsh(&act.adapter_name, "ipv6", &act.target_ipv6);
        } else if adapter_static_v6
            .get(act.interface_guid.as_str())
            .copied()
            .unwrap_or(false)
        {
            let _ = reset_adapter_dns_dhcp(&act.adapter_name, "ipv6");
        }
        if let Some(ref tpl) = act.doh_template
            && overview.windows.supports_native_doh
        {
            for ip in &act.target_ipv4 {
                configure_win11_doh_server(&act.interface_guid, ip, tpl, req.encrypted_only)?;
            }
            for ip6 in &act.target_ipv6 {
                let _ = configure_win11_doh_server(&act.interface_guid, ip6, tpl, req.encrypted_only);
            }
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

/// Panic Reset: restores DHCP DNS on physical adapters and clears per-interface DoH flags
/// without touching VPN routes or stopping VPN services.
pub fn execute_panic_reset(store: &ConfigStore, dry_run: bool) -> Result<ApplyOutcome> {
    let doh_summary = inspect_doh_summary();
    let overview = inspect_network_overview(&doh_summary.registered_ipv6_ips)?;
    let nrpt_audit = audit_nrpt_rules();

    let actions: Vec<ApplyActionPlan> = overview
        .adapters
        .iter()
        .filter(|a| !a.is_vpn)
        .map(|a| ApplyActionPlan {
            adapter_name: a.name.clone(),
            interface_guid: a.interface_guid.clone(),
            is_vpn: false,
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

    let backup = store.save_backup(BackupSnapshot {
        id: String::new(),
        label: "pre-panic-reset".to_string(),
        created_at: Utc::now(),
        adapters: overview.adapters.clone(),
        nrpt_rules: nrpt_audit.rules,
    })?;

    for act in &actions {
        reset_adapter_dns_dhcp(&act.adapter_name, "ipv4")?;
        let _ = reset_adapter_dns_dhcp(&act.adapter_name, "ipv6");
        clear_interface_doh_flags(&act.interface_guid);
    }
    let _ = flush_dns_cache();

    Ok(ApplyOutcome {
        success: true,
        dry_run: false,
        backup_id: Some(backup.id),
        nrpt_cleaned: 0,
        actions,
        warnings: vec![],
        error: None,
    })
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
    let active_guids: HashSet<String> = inspect_network_overview(&doh_sum.registered_ipv6_ips)
        .map(|o| o.adapters.into_iter().map(|a| a.interface_guid).collect())
        .unwrap_or_default();
    let template_by_ip: HashMap<&str, &str> = doh_sum
        .entries
        .iter()
        .map(|e| (e.server_ip.as_str(), e.template.as_str()))
        .collect();
    let supports_native_doh = crate::adapters::inspect_windows_version().supports_native_doh;

    let mut actions = Vec::new();
    for a in &snap.adapters {
        if a.is_vpn && !active_guids.contains(&a.interface_guid) {
            continue;
        }
        clear_interface_doh_flags(&a.interface_guid);

        if a.ipv4_dhcp || a.ipv4_dns.is_empty() {
            reset_adapter_dns_dhcp(&a.name, "ipv4")?;
        } else {
            set_adapter_dns_netsh(&a.name, "ipv4", &a.ipv4_dns)?;
        }
        if a.ipv6_dhcp || a.ipv6_dns.is_empty() {
            let _ = reset_adapter_dns_dhcp(&a.name, "ipv6");
        } else {
            let _ = set_adapter_dns_netsh(&a.name, "ipv6", &a.ipv6_dns);
        }

        let mut restored_tpl: Option<String> = None;
        let mut restored_flags: Option<u64> = None;
        if supports_native_doh && !a.doh_flags.is_empty() {
            for ip in a.ipv4_dns.iter().chain(a.ipv6_dns.iter()) {
                if let Some(&flags) = a.doh_flags.get(ip)
                    && let Some(&tpl) = template_by_ip.get(ip.as_str())
                {
                    let encrypted_only = flags >= crate::doh::DOH_FLAG_ENCRYPTED_ONLY;
                    let _ = configure_win11_doh_server(
                        &a.interface_guid,
                        ip,
                        tpl,
                        encrypted_only,
                    );
                    if restored_tpl.is_none() {
                        restored_tpl = Some(tpl.to_string());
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
        let _ = restore_nrpt_rules(&snap.nrpt_rules);
    }
    let _ = flush_dns_cache();

    Ok(ApplyOutcome {
        success: true,
        dry_run: false,
        backup_id: Some(snap.id.clone()),
        nrpt_cleaned: 0,
        actions,
        warnings: vec![],
        error: None,
    })
}

fn set_adapter_dns_netsh(adapter_name: &str, family: &str, servers: &[String]) -> Result<()> {
    let Some(primary) = servers.first() else {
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
        .with_context(|| format!("failed to run netsh set dnsservers ({family}) on {adapter_name}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        bail!("netsh set dnsservers failed on '{adapter_name}': {stdout} {stderr}");
    }

    for (idx, secondary) in servers.iter().skip(1).enumerate() {
        let _ = Command::new("netsh")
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
            .output();
    }
    Ok(())
}

fn reset_adapter_dns_dhcp(adapter_name: &str, family: &str) -> Result<()> {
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
