use crate::privileged::{
    available_backups, dispatch_apply, dispatch_clean_nrpt, dispatch_install_service,
    dispatch_panic_reset, dispatch_uninstall_service, execute_browser_policy,
    restore_available_backup,
};
use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use dnsplane_core::catalog_sync::sync_catalog_from_url;
use dnsplane_core::model::{BackupSnapshot, ResolverCategory, TargetMode};
use dnsplane_core::store::ConfigStore;
use dnsplane_probe::{
    BrowserPolicyAction, ProbeGoal, audit_installed_browsers, check_captive_portal,
    run_availability_matrix, run_deep_probe,
};
use dnsplane_win::{
    ApplyRequest, audit_nrpt_rules, inspect_doh_summary, inspect_network_overview,
    query_service_status,
};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "dnsplane",
    version,
    about = "DNSPlane — Native Windows DNS, DoH & Split-DNS Manager (GUI + CLI + Service)"
)]
pub struct Cli {
    /// Run in Windows Service mode (invoked by Windows SCM)
    #[arg(long, hide = true)]
    pub service: bool,

    /// Internal elevated apply helper mode
    #[arg(long, hide = true)]
    pub internal_apply: Option<PathBuf>,

    /// Output path for internal elevated apply helper
    #[arg(long, hide = true)]
    pub result: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliTargetMode {
    Auto,
    Vpn,
    Physical,
    Both,
}

impl From<CliTargetMode> for TargetMode {
    fn from(v: CliTargetMode) -> Self {
        match v {
            CliTargetMode::Auto => TargetMode::Auto,
            CliTargetMode::Vpn => TargetMode::Vpn,
            CliTargetMode::Physical => TargetMode::Physical,
            CliTargetMode::Both => TargetMode::Both,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliGoal {
    Auto,
    AiAccess,
    Speed,
    Privacy,
    Adblock,
}

impl From<CliGoal> for ProbeGoal {
    fn from(v: CliGoal) -> Self {
        match v {
            CliGoal::Auto => ProbeGoal::Auto,
            CliGoal::AiAccess => ProbeGoal::AiAccess,
            CliGoal::Speed => ProbeGoal::Speed,
            CliGoal::Privacy => ProbeGoal::Privacy,
            CliGoal::Adblock => ProbeGoal::Adblock,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Inspect adapters, VPN state, IPv4+IPv6 DoH templates, IPv6 leak risk, and NRPT summary
    Status {
        #[arg(long)]
        json: bool,
    },
    /// List all curated + custom DNS resolvers
    List {
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Run fast parallel DoH availability benchmark across all resolvers
    Check {
        #[arg(long, value_enum, default_value = "auto")]
        goal: CliGoal,
        #[arg(long, default_value_t = 3)]
        timeout: u64,
        #[arg(long)]
        json: bool,
    },
    /// Run deep End-to-End DNS + strict TLS + HTTPS reachability probe for a resolver
    Probe {
        resolver_id: String,
        #[arg(long, default_value_t = 4)]
        timeout: u64,
        #[arg(long)]
        json: bool,
    },
    /// Switch Windows DNS & DoH to a resolver profile (supports --dry-run)
    Switch {
        resolver_id: String,
        #[arg(long, value_enum, default_value = "auto")]
        target_mode: CliTargetMode,
        #[arg(long)]
        clean_nrpt: bool,
        #[arg(long)]
        allow_plaintext_fallback: bool,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    /// Panic Reset physical adapters back to DHCP (preserves active VPN routes)
    Reset {
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    /// Audit or clean conflicting Windows NRPT rules
    Nrpt {
        #[arg(default_value = "status")]
        action: String,
        #[arg(long)]
        json: bool,
    },
    /// List or restore local DNS/NRPT backup snapshots
    Backups {
        #[arg(default_value = "list")]
        action: String,
        #[arg(long)]
        id: Option<String>,
        #[arg(long)]
        restore_nrpt: bool,
        #[arg(long)]
        json: bool,
    },
    /// Read-only audit of Chrome, Edge, Yandex, Brave, Vivaldi, Opera/GX, Chromium, Firefox & Zen Secure DNS settings
    BrowserAudit {
        #[arg(long)]
        json: bool,
    },
    /// Set or reset Windows Secure DNS policy for a browser (apply | follow-os | reset)
    BrowserDns {
        /// Browser ID (chrome, edge, yandex, brave, vivaldi, chromium, firefox)
        browser_id: String,
        /// Action: apply, follow-os, or reset
        action: String,
        /// Resolver ID from DNSPlane catalog (for 'apply')
        #[arg(long)]
        resolver: Option<String>,
        /// Direct HTTPS DoH URL (for 'apply', overrides --resolver)
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Check for Wi-Fi Captive Portals via NCSI probe
    CaptiveCheck {
        #[arg(long)]
        json: bool,
    },
    /// Manage optional DNSPlane Windows background service (status | install | uninstall)
    Service {
        #[arg(default_value = "status")]
        action: String,
        #[arg(long)]
        json: bool,
    },
    /// Refresh built-in resolver catalog from GitHub (preserves custom resolvers)
    UpdateCatalog {
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Export the built-in resolver catalog JSON to stdout
    ExportCatalog,
}

pub async fn run_cli_command(cmd: Commands) -> Result<()> {
    let store = ConfigStore::new(ConfigStore::default_app_dir())?;
    match cmd {
        Commands::Status { json } => {
            let doh = inspect_doh_summary();
            let net = inspect_network_overview(&doh.registered_ipv6_ips)?;
            let nrpt = audit_nrpt_rules();
            let svc = query_service_status();
            let payload = serde_json::json!({
                "network": net,
                "doh": doh,
                "nrpt": {
                    "totalRules": nrpt.total_rules,
                    "flaggedCount": nrpt.flagged_count,
                    "cleanCount": nrpt.clean_count,
                },
                "service": svc,
            });
            if json {
                println!("{}", serde_json::to_string_pretty(&payload)?);
            } else {
                println!(
                    "DNSPlane Status | {} {} (Build {}) | Elevated: {}",
                    net.windows.product_name,
                    net.windows.display_version,
                    net.windows.build_number,
                    net.is_elevated
                );
                println!(
                    "VPN: {} ({})",
                    if net.vpn.active { "ACTIVE" } else { "OFF" },
                    net.vpn.adapters.join(", ")
                );
                println!(
                    "DoH Templates: IPv4={}, IPv6={} | IPv6 Leak Risk: {}",
                    doh.ipv4_templates, doh.ipv6_templates, net.ipv6_leak.has_leak_risk
                );
                println!(
                    "NRPT: Total={}, Flagged={} | Service: {} (Pipe={})",
                    nrpt.total_rules, nrpt.flagged_count, svc.state_label, svc.pipe_reachable
                );
            }
        }
        Commands::List { category, json } => {
            let cat = store.effective_catalog();
            let filtered: Vec<_> = cat
                .resolvers
                .into_iter()
                .filter(|r| {
                    category.as_ref().is_none_or(|want| {
                        let cat_str = serde_json::to_value(r.category)
                            .ok()
                            .and_then(|v| v.as_str().map(str::to_string))
                            .unwrap_or_default();
                        cat_str.eq_ignore_ascii_case(want)
                    })
                })
                .collect();
            if json {
                println!("{}", serde_json::to_string_pretty(&filtered)?);
            } else {
                for r in filtered {
                    println!(
                        "{:<22} | {:<10} | {:<28} | {}",
                        r.id,
                        format!("{:?}", r.category),
                        r.name,
                        r.doh_url
                    );
                }
            }
        }
        Commands::Check {
            goal,
            timeout,
            json,
        } => {
            let cat = store.effective_catalog();
            let doh = inspect_doh_summary();
            let vpn_active = inspect_network_overview(&doh.registered_ipv6_ips)
                .map(|n| n.vpn.active)
                .unwrap_or(false);
            let matrix =
                run_availability_matrix(&cat.resolvers, vpn_active, goal.into(), timeout).await;
            if json {
                println!("{}", serde_json::to_string_pretty(&matrix)?);
            } else {
                println!(
                    "Checked {} resolvers in {}ms (VPN={}) | Top 3: {}",
                    matrix.results.len(),
                    matrix.duration_ms,
                    matrix.vpn_active,
                    matrix.recommended_ids.join(", ")
                );
                for r in &matrix.results {
                    println!(
                        "  {:<22} | {:<8} | {:>7}",
                        r.resolver_id,
                        format!("{:?}", r.status),
                        r.latency_ms
                            .map(|v| format!("{v:.0}ms"))
                            .unwrap_or_else(|| "-".to_string())
                    );
                }
            }
        }
        Commands::Probe {
            resolver_id,
            timeout,
            json,
        } => {
            let cat = store.effective_catalog();
            let prof = cat
                .resolvers
                .into_iter()
                .find(|r| r.id.eq_ignore_ascii_case(&resolver_id))
                .with_context(|| format!("unknown resolver '{resolver_id}'"))?;
            let report = run_deep_probe(&prof, &[], timeout).await;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "Deep E2E Probe: {} ({}/{}) in {}ms",
                    report.resolver_name, report.ok_count, report.total_count, report.duration_ms
                );
                for d in &report.domains {
                    println!(
                        "  {:<30} | {:<14} | DNS={:<6} | HTTPS={:<6} | HTTP={:?}",
                        d.domain,
                        format!("{:?}", d.verdict),
                        d.dns_ms
                            .map(|v| format!("{v:.0}ms"))
                            .unwrap_or_else(|| "-".into()),
                        d.tls_https_ms
                            .map(|v| format!("{v:.0}ms"))
                            .unwrap_or_else(|| "-".into()),
                        d.http_status
                    );
                }
            }
        }
        Commands::Switch {
            resolver_id,
            target_mode,
            clean_nrpt,
            allow_plaintext_fallback,
            dry_run,
            json,
        } => {
            let cat = store.effective_catalog();
            let prof = cat
                .resolvers
                .into_iter()
                .find(|r| r.id.eq_ignore_ascii_case(&resolver_id))
                .with_context(|| format!("unknown resolver '{resolver_id}'"))?;
            let req = ApplyRequest {
                profile: prof.clone(),
                target_mode: target_mode.into(),
                encrypted_only: !allow_plaintext_fallback,
                enable_ipv6: prof.category != ResolverCategory::AiAccess,
                clean_nrpt,
                dry_run,
                override_loopback_ipv4: None,
            };

            let outcome = dispatch_apply(&store, req).await?;

            if json {
                println!("{}", serde_json::to_string_pretty(&outcome)?);
            } else {
                println!(
                    "{} switch -> {} ({} adapter(s), backup={:?})",
                    if outcome.dry_run { "[DRY-RUN]" } else { "[OK]" },
                    prof.name,
                    outcome.actions.len(),
                    outcome.backup_id
                );
            }
        }
        Commands::Reset { dry_run, json } => {
            let outcome = dispatch_panic_reset(&store, dry_run).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&outcome)?);
            } else {
                println!(
                    "{} reset completed ({} adapter(s))",
                    if outcome.dry_run { "[DRY-RUN]" } else { "[OK]" },
                    outcome.actions.len()
                );
            }
        }
        Commands::Nrpt { action, json } => match action.to_ascii_lowercase().as_str() {
            "status" => {
                let audit = audit_nrpt_rules();
                if json {
                    println!("{}", serde_json::to_string_pretty(&audit)?);
                } else {
                    println!(
                        "NRPT Audit: total={}, flagged={}, clean={}",
                        audit.total_rules, audit.flagged_count, audit.clean_count
                    );
                }
            }
            "clean" => {
                let doh = inspect_doh_summary();
                let overview = inspect_network_overview(&doh.registered_ipv6_ips)?;
                store
                    .save_backup(BackupSnapshot {
                        id: String::new(),
                        label: "pre-nrpt-clean".into(),
                        created_at: chrono::Utc::now(),
                        adapters: overview.adapters,
                        nrpt_rules: audit_nrpt_rules().rules,
                    })
                    .context("Could not save backup before NRPT cleanup")?;
                let removed = dispatch_clean_nrpt().await?;
                if json {
                    println!("{}", serde_json::json!({ "removed": removed }));
                } else {
                    println!("Cleaned {removed} flagged NRPT rule(s).");
                }
            }
            other => bail!("unknown nrpt action '{other}' (expected status | clean)"),
        },
        Commands::Backups {
            action,
            id,
            restore_nrpt,
            json,
        } => match action.to_ascii_lowercase().as_str() {
            "list" => {
                let list = available_backups(&store).await?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&list)?);
                } else {
                    for b in list {
                        println!(
                            "{} | {} | {} adapters",
                            b.id,
                            b.created_at,
                            b.adapters.len()
                        );
                    }
                }
            }
            "restore" => {
                let backup_id = id.context("--id <backup_id> is required for restore")?;
                let outcome = restore_available_backup(&store, backup_id, restore_nrpt).await?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&outcome)?);
                } else {
                    println!("Restored backup ({} adapter(s)).", outcome.actions.len());
                    for warning in outcome.warnings {
                        eprintln!("{warning}");
                    }
                }
            }
            other => bail!("unknown backups action '{other}' (expected list | restore)"),
        },
        Commands::BrowserAudit { json } => {
            let findings = audit_installed_browsers();
            if json {
                println!("{}", serde_json::to_string_pretty(&findings)?);
            } else {
                for f in findings {
                    println!(
                        "{:<18} | {:<10} | {:?} | bypass={} | {}",
                        f.browser,
                        f.policy_scope.as_deref().unwrap_or("user"),
                        f.mode,
                        f.bypasses_system_dns,
                        f.detail_en
                    );
                }
            }
        }
        Commands::BrowserDns {
            browser_id,
            action,
            resolver,
            url,
            json,
        } => {
            let policy_action = match action.trim().to_ascii_lowercase().as_str() {
                "apply" | "apply-doh" | "doh" => {
                    let doh_url = if let Some(raw_url) = url {
                        raw_url
                    } else if let Some(res_id) = resolver {
                        let cat = store.effective_catalog();
                        let prof = cat
                            .resolvers
                            .into_iter()
                            .find(|r| r.id.eq_ignore_ascii_case(&res_id))
                            .with_context(|| format!("unknown resolver '{res_id}'"))?;
                        prof.doh_url
                    } else {
                        bail!("'apply' requires either --resolver <id> or --url <https://...>");
                    };
                    BrowserPolicyAction::ApplyDoh { doh_url }
                }
                "follow-os" | "follow-system-dns" | "off" => BrowserPolicyAction::FollowSystemDns,
                "reset" | "reset-policy" | "clear" => BrowserPolicyAction::ResetPolicy,
                other => bail!(
                    "unknown browser-dns action '{other}' (expected apply | follow-os | reset)"
                ),
            };
            let message = execute_browser_policy(browser_id, policy_action).await?;
            let browsers = audit_installed_browsers();
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "message": message,
                        "browsers": browsers,
                    }))?
                );
            } else {
                println!("[OK] {message}");
                println!("Restart the browser for the updated Windows policy to take effect.");
            }
        }
        Commands::CaptiveCheck { json } => {
            let status = check_captive_portal().await;
            if json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else {
                println!(
                    "Captive Portal: detected={}, online={} ({})",
                    status.detected, status.online, status.detail
                );
            }
        }
        Commands::Service { action, json } => match action.to_ascii_lowercase().as_str() {
            "status" => {
                let st = query_service_status();
                if json {
                    println!("{}", serde_json::to_string_pretty(&st)?);
                } else {
                    println!(
                        "DNSPlaneService: installed={}, running={}, state={}, pipe={}",
                        st.installed, st.running, st.state_label, st.pipe_reachable
                    );
                }
            }
            "install" => {
                dispatch_install_service().await?;
                if json {
                    println!("{}", serde_json::json!({ "installed": true }));
                } else {
                    println!("DNSPlaneService installed and started.");
                }
            }
            "uninstall" => {
                dispatch_uninstall_service().await?;
                if json {
                    println!("{}", serde_json::json!({ "uninstalled": true }));
                } else {
                    println!("DNSPlaneService uninstalled.");
                }
            }
            other => {
                bail!("unknown service action '{other}' (expected status | install | uninstall)")
            }
        },
        Commands::UpdateCatalog { url, json } => {
            let settings = store.load_settings();
            let target = url.unwrap_or(settings.catalog_url);
            let updated = sync_catalog_from_url(&store, &target).await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&updated)?);
            } else {
                println!(
                    "Catalog updated: {} resolvers (updated_at={})",
                    updated.resolvers.len(),
                    updated.updated_at
                );
            }
        }
        Commands::ExportCatalog => {
            let cat = dnsplane_core::builtin_catalog();
            println!("{}", serde_json::to_string_pretty(&cat)?);
        }
    }
    Ok(())
}
