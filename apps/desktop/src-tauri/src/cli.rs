use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use dnsplane_core::catalog_sync::sync_catalog_from_url;
use dnsplane_core::model::{BackupSnapshot, ResolverCategory, TargetMode};
use dnsplane_core::store::ConfigStore;
use dnsplane_probe::{
    BrowserPolicyAction, ProbeGoal, apply_browser_policy, audit_installed_browsers,
    browser_policy_requires_elevation, check_captive_portal, run_availability_matrix,
    run_deep_probe,
};
use dnsplane_win::{
    ApplyOutcome, ApplyRequest, ServiceCommand, ServiceResponse, audit_nrpt_rules,
    clean_flagged_nrpt_rules, execute_apply_request, execute_panic_reset, execute_restore_backup,
    execute_restore_backup_snapshot, inspect_doh_summary, inspect_network_overview,
    install_service, is_elevated, is_service_pipe_reachable, query_service_status,
    run_elevated_apply_plan, send_service_command, uninstall_service,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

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

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum ElevatedPlan {
    Apply { request: ApplyRequest },
    PanicReset,
    CleanNrpt,
    RestoreBackup {
        backup_id: String,
        restore_nrpt: bool,
        #[serde(default)]
        snapshot: Option<BackupSnapshot>,
    },
    InstallService,
    UninstallService,
    SetBrowserPolicy {
        browser_id: String,
        action: BrowserPolicyAction,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevatedResult {
    pub ok: bool,
    pub message: String,
    pub apply_outcome: Option<ApplyOutcome>,
    pub nrpt_cleaned: Option<usize>,
}

pub async fn available_backups(store: &ConfigStore) -> Result<Vec<BackupSnapshot>> {
    let mut list = store.list_backups()?;
    let service = query_service_status();
    if service.running || service.pipe_reachable {
        match send_service_command(&ServiceCommand::ListBackups).await? {
            ServiceResponse::BackupList { backups } => {
                for mut backup in backups {
                    backup.id = format!("service:{}", backup.id);
                    list.push(backup);
                }
            }
            ServiceResponse::Error { message }
                if message.contains("unknown variant") && message.contains("list-backups") => {}
            ServiceResponse::Error { message } => bail!(message),
            response => bail!("Unexpected backup list response: {response:?}"),
        }
    }
    list.sort_by_key(|b| std::cmp::Reverse(b.created_at));
    Ok(list)
}

pub async fn restore_available_backup(
    store: &ConfigStore,
    backup_id: String,
    restore_nrpt: bool,
) -> Result<ApplyOutcome> {
    use dnsplane_win::pipe_ipc::RestoreBackupRequest;

    let service_id = backup_id.strip_prefix("service:");
    if service_id.is_none() {
        match store.load_backup(&backup_id) {
            Ok(snapshot) if is_elevated() => {
                return execute_restore_backup_snapshot(&snapshot, restore_nrpt);
            }
            Ok(snapshot) => {
                let plan = ElevatedPlan::RestoreBackup {
                    backup_id,
                    restore_nrpt,
                    snapshot: Some(snapshot),
                };
                let result: ElevatedResult = tokio::task::spawn_blocking(move || {
                    run_elevated_apply_plan(&plan, Duration::from_secs(30))
                })
                .await??;
                if !result.ok {
                    bail!(result.message);
                }
                return result.apply_outcome.context("Missing restore outcome");
            }
            Err(error)
                if error
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) => {}
            Err(error) => return Err(error),
        }
    }
    let command = ServiceCommand::RestoreBackup(RestoreBackupRequest {
        backup_id: service_id.unwrap_or(&backup_id).to_owned(),
        restore_nrpt,
    });
    match send_service_command(&command).await? {
        ServiceResponse::ApplyResult { outcome } => Ok(outcome),
        ServiceResponse::Error { message } => bail!(message),
        response => bail!("Unexpected restore response: {response:?}"),
    }
}

pub async fn execute_browser_policy(
    browser_id: String,
    action: BrowserPolicyAction,
) -> Result<String> {
    let needs_elevation = browser_policy_requires_elevation(&browser_id, &action)?;
    if !needs_elevation || is_elevated() {
        return apply_browser_policy(&browser_id, &action);
    }
    let plan = ElevatedPlan::SetBrowserPolicy { browser_id, action };
    let res: ElevatedResult = tokio::task::spawn_blocking(move || {
        run_elevated_apply_plan(&plan, Duration::from_secs(30))
    })
    .await??;
    if !res.ok {
        bail!(res.message);
    }
    Ok(res.message)
}

pub async fn run_internal_apply(plan_path: PathBuf, result_path: PathBuf) -> Result<()> {
    let store = ConfigStore::new(ConfigStore::default_app_dir())?;
    let raw = fs::read_to_string(&plan_path)
        .with_context(|| format!("failed to read plan {}", plan_path.display()))?;
    let plan: ElevatedPlan = serde_json::from_str(&raw)?;

    let res = match plan {
        ElevatedPlan::Apply { request } => match execute_apply_request(&store, &request).await {
            Ok(outcome) => ElevatedResult {
                ok: outcome.success,
                message: "Applied successfully".to_string(),
                apply_outcome: Some(outcome),
                nrpt_cleaned: None,
            },
            Err(e) => ElevatedResult {
                ok: false,
                message: e.to_string(),
                apply_outcome: None,
                nrpt_cleaned: None,
            },
        },
        ElevatedPlan::PanicReset => match execute_panic_reset(&store, false) {
            Ok(outcome) => ElevatedResult {
                ok: outcome.success,
                message: "Reset to DHCP completed".to_string(),
                apply_outcome: Some(outcome),
                nrpt_cleaned: None,
            },
            Err(e) => ElevatedResult {
                ok: false,
                message: e.to_string(),
                apply_outcome: None,
                nrpt_cleaned: None,
            },
        },
        ElevatedPlan::CleanNrpt => match clean_flagged_nrpt_rules() {
            Ok(removed) => ElevatedResult {
                ok: true,
                message: format!("Cleaned {removed} flagged NRPT rule(s)"),
                apply_outcome: None,
                nrpt_cleaned: Some(removed),
            },
            Err(e) => ElevatedResult {
                ok: false,
                message: e.to_string(),
                apply_outcome: None,
                nrpt_cleaned: None,
            },
        },
        ElevatedPlan::RestoreBackup {
            backup_id,
            restore_nrpt,
            snapshot,
        } => {
            let outcome_res = if let Some(ref snap) = snapshot {
                execute_restore_backup_snapshot(snap, restore_nrpt)
            } else {
                execute_restore_backup(&store, &backup_id, restore_nrpt)
            };
            match outcome_res {
                Ok(outcome) => ElevatedResult {
                    ok: outcome.success,
                    message: "Backup restored".to_string(),
                    apply_outcome: Some(outcome),
                    nrpt_cleaned: None,
                },
                Err(e) => ElevatedResult {
                    ok: false,
                    message: e.to_string(),
                    apply_outcome: None,
                    nrpt_cleaned: None,
                },
            }
        }
        ElevatedPlan::InstallService => match install_service() {
            Ok(()) => ElevatedResult {
                ok: true,
                message: "DNSPlaneService installed and started".to_string(),
                apply_outcome: None,
                nrpt_cleaned: None,
            },
            Err(e) => ElevatedResult {
                ok: false,
                message: e.to_string(),
                apply_outcome: None,
                nrpt_cleaned: None,
            },
        },
        ElevatedPlan::UninstallService => match uninstall_service() {
            Ok(()) => ElevatedResult {
                ok: true,
                message: "DNSPlaneService uninstalled".to_string(),
                apply_outcome: None,
                nrpt_cleaned: None,
            },
            Err(e) => ElevatedResult {
                ok: false,
                message: e.to_string(),
                apply_outcome: None,
                nrpt_cleaned: None,
            },
        },
        ElevatedPlan::SetBrowserPolicy { browser_id, action } => {
            match apply_browser_policy(&browser_id, &action) {
                Ok(message) => ElevatedResult {
                    ok: true,
                    message,
                    apply_outcome: None,
                    nrpt_cleaned: None,
                },
                Err(e) => ElevatedResult {
                    ok: false,
                    message: e.to_string(),
                    apply_outcome: None,
                    nrpt_cleaned: None,
                },
            }
        }
    };

    let out_json = serde_json::to_string_pretty(&res)?;
    fs::write(&result_path, out_json.as_bytes())?;
    Ok(())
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
                        d.dns_ms.map(|v| format!("{v:.0}ms")).unwrap_or_else(|| "-".into()),
                        d.tls_https_ms.map(|v| format!("{v:.0}ms")).unwrap_or_else(|| "-".into()),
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

            let outcome = if dry_run || is_elevated() {
                execute_apply_request(&store, &req).await?
            } else if is_service_pipe_reachable() {
                match send_service_command(&ServiceCommand::ApplyOsProfile { request: req }).await? {
                    ServiceResponse::ApplyResult { outcome } => outcome,
                    ServiceResponse::Error { message } => bail!(message),
                    other => bail!("unexpected service response: {other:?}"),
                }
            } else {
                let res: ElevatedResult = run_elevated_apply_plan(
                    &ElevatedPlan::Apply { request: req },
                    Duration::from_secs(30),
                )?;
                if !res.ok {
                    bail!(res.message);
                }
                res.apply_outcome.context("missing elevated apply outcome")?
            };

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
            let outcome = if dry_run || is_elevated() {
                execute_panic_reset(&store, dry_run)?
            } else if is_service_pipe_reachable() {
                match send_service_command(&ServiceCommand::PanicReset).await? {
                    ServiceResponse::ApplyResult { outcome } => outcome,
                    ServiceResponse::Error { message } => bail!(message),
                    other => bail!("unexpected service response: {other:?}"),
                }
            } else {
                let res: ElevatedResult =
                    run_elevated_apply_plan(&ElevatedPlan::PanicReset, Duration::from_secs(30))?;
                if !res.ok {
                    bail!(res.message);
                }
                res.apply_outcome.context("missing reset outcome")?
            };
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
                store.save_backup(BackupSnapshot {
                    id: String::new(),
                    label: "pre-nrpt-clean".into(),
                    created_at: chrono::Utc::now(),
                    adapters: overview.adapters,
                    nrpt_rules: audit_nrpt_rules().rules,
                }).context("Could not save backup before NRPT cleanup")?;
                let removed = if is_elevated() {
                    clean_flagged_nrpt_rules()?
                } else if is_service_pipe_reachable() {
                    match send_service_command(&ServiceCommand::CleanNrpt).await? {
                        ServiceResponse::NrptCleaned { removed } => removed,
                        ServiceResponse::Error { message } => bail!(message),
                        _ => 0,
                    }
                } else {
                    let res: ElevatedResult =
                        run_elevated_apply_plan(&ElevatedPlan::CleanNrpt, Duration::from_secs(30))?;
                    if !res.ok {
                        bail!(res.message);
                    }
                    res.nrpt_cleaned.unwrap_or(0)
                };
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
                        println!("{} | {} | {} adapters", b.id, b.created_at, b.adapters.len());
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
                    for warning in outcome.warnings { eprintln!("{warning}"); }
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
                if is_elevated() {
                    install_service()?;
                } else {
                    let res: ElevatedResult = run_elevated_apply_plan(
                        &ElevatedPlan::InstallService,
                        Duration::from_secs(30),
                    )?;
                    if !res.ok {
                        bail!(res.message);
                    }
                }
                if json {
                    println!("{}", serde_json::json!({ "installed": true }));
                } else {
                    println!("DNSPlaneService installed and started.");
                }
            }
            "uninstall" => {
                if is_elevated() {
                    uninstall_service()?;
                } else {
                    let res: ElevatedResult = run_elevated_apply_plan(
                        &ElevatedPlan::UninstallService,
                        Duration::from_secs(30),
                    )?;
                    if !res.ok {
                        bail!(res.message);
                    }
                }
                if json {
                    println!("{}", serde_json::json!({ "uninstalled": true }));
                } else {
                    println!("DNSPlaneService uninstalled.");
                }
            }
            other => bail!("unknown service action '{other}' (expected status | install | uninstall)"),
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
