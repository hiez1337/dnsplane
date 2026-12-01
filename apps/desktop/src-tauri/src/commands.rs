use crate::cli::{ElevatedPlan, ElevatedResult};
use dnsplane_core::catalog_sync::sync_catalog_from_url;
use dnsplane_core::model::{
    AppSettings, BackupSnapshot, ResolverCatalog, ResolverCategory, SplitDnsRule, TargetMode,
    UserBundle,
};
use dnsplane_core::personal_doh::{PersonalProvider, build_personal_resolver};
use dnsplane_core::store::ConfigStore;
use dnsplane_probe::{
    AvailabilityMatrix, BrowserDnsFinding, CaptivePortalStatus, DeepProbeReport, ProbeGoal,
    audit_installed_browsers, check_captive_portal, run_availability_matrix, run_deep_probe,
};
use dnsplane_proxy::{ProxyStats, QueryEvent};
use dnsplane_win::{
    ApplyOutcome, ApplyRequest, DohStatusSummary, NetworkOverview, NrptAuditReport, ServiceCommand,
    ServiceInstallStatus, ServiceResponse, audit_nrpt_rules, clean_flagged_nrpt_rules,
    execute_apply_request, execute_panic_reset, execute_restore_backup,
    execute_restore_backup_snapshot, inspect_doh_summary, inspect_network_overview,
    install_service, is_elevated, is_service_pipe_reachable, query_service_status,
    run_elevated_apply_plan, send_service_command, uninstall_service,
};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tauri::State;

pub struct AppState {
    pub store: ConfigStore,
    pub captive_pause_backup_id: Arc<Mutex<Option<String>>>,
    pub captive_pause_prev_resolver_id: Arc<Mutex<Option<String>>>,
}

async fn run_elevated_plan_async(plan: ElevatedPlan) -> Result<ElevatedResult, String> {
    tokio::task::spawn_blocking(move || run_elevated_apply_plan(&plan, Duration::from_secs(30)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FullStatusPayload {
    pub network: NetworkOverview,
    pub doh: DohStatusSummary,
    pub nrpt: NrptAuditReport,
    pub service: ServiceInstallStatus,
    pub proxy_stats: Option<ProxyStats>,
    pub settings: AppSettings,
    pub captive_paused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryLogPayload {
    pub events: Vec<QueryEvent>,
    pub paused: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddPersonalResolverInput {
    pub provider: PersonalProvider,
    pub endpoint_or_id: String,
    pub display_name: Option<String>,
    pub device_name: Option<String>,
    #[serde(default)]
    pub extra_ipv4: Vec<String>,
}

#[tauri::command]
pub async fn get_full_status(state: State<'_, AppState>) -> Result<FullStatusPayload, String> {
    let doh = inspect_doh_summary();
    let network = inspect_network_overview(&doh.registered_ipv6_ips).map_err(|e| e.to_string())?;
    let nrpt = audit_nrpt_rules();
    let service = query_service_status();
    let settings = state.store.load_settings();
    let proxy_stats = if service.pipe_reachable {
        match send_service_command(&ServiceCommand::GetProxyStatus).await {
            Ok(ServiceResponse::ProxyStatus { stats }) => stats,
            _ => None,
        }
    } else {
        None
    };
    let captive_paused = state.captive_pause_backup_id.lock().is_some();

    Ok(FullStatusPayload {
        network,
        doh,
        nrpt,
        service,
        proxy_stats,
        settings,
        captive_paused,
    })
}

#[tauri::command]
pub fn get_catalog(state: State<'_, AppState>) -> ResolverCatalog {
    state.store.effective_catalog()
}

#[tauri::command]
pub async fn sync_catalog(state: State<'_, AppState>) -> Result<ResolverCatalog, String> {
    let settings = state.store.load_settings();
    sync_catalog_from_url(&state.store, &settings.catalog_url)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<AppSettings, String> {
    state.store.save_settings(&settings).map_err(|e| e.to_string())?;
    Ok(settings)
}

#[tauri::command]
pub fn add_personal_resolver(
    state: State<'_, AppState>,
    input: AddPersonalResolverInput,
) -> Result<ResolverCatalog, String> {
    let profile = build_personal_resolver(
        input.provider,
        &input.endpoint_or_id,
        input.display_name.as_deref(),
        input.device_name.as_deref(),
        input.extra_ipv4,
    )
    .map_err(|e| e.to_string())?;

    let mut custom = state.store.load_custom_resolvers();
    custom.retain(|r| r.id != profile.id);
    custom.push(profile);
    state
        .store
        .save_custom_resolvers(&custom)
        .map_err(|e| e.to_string())?;
    Ok(state.store.effective_catalog())
}

#[tauri::command]
pub fn delete_custom_resolver(
    state: State<'_, AppState>,
    resolver_id: String,
) -> Result<ResolverCatalog, String> {
    let mut custom = state.store.load_custom_resolvers();
    custom.retain(|r| r.id != resolver_id);
    state
        .store
        .save_custom_resolvers(&custom)
        .map_err(|e| e.to_string())?;
    Ok(state.store.effective_catalog())
}

#[tauri::command]
pub fn get_split_rules(state: State<'_, AppState>) -> Vec<SplitDnsRule> {
    state.store.load_rules()
}

#[tauri::command]
pub async fn save_split_rules(
    state: State<'_, AppState>,
    rules: Vec<SplitDnsRule>,
) -> Result<Vec<SplitDnsRule>, String> {
    state.store.save_rules(&rules).map_err(|e| e.to_string())?;
    if is_service_pipe_reachable() {
        let cat = state.store.effective_catalog();
        let settings = state.store.load_settings();
        let _ = send_service_command(&ServiceCommand::ReloadSplitRules {
            resolvers: cat.resolvers,
            rules: rules.clone(),
            default_upstream_id: settings.default_split_upstream_id,
            fallback_upstream_ids: settings.fallback_split_upstream_ids,
            bypass_lan: settings.bypass_lan_domains,
        })
        .await;
    }
    Ok(rules)
}

#[tauri::command]
pub async fn run_availability_check(
    state: State<'_, AppState>,
    goal: ProbeGoal,
    timeout_secs: Option<u64>,
) -> Result<AvailabilityMatrix, String> {
    let cat = state.store.effective_catalog();
    let doh = inspect_doh_summary();
    let vpn_active = inspect_network_overview(&doh.registered_ipv6_ips)
        .map(|n| n.vpn.active)
        .unwrap_or(false);
    Ok(run_availability_matrix(
        &cat.resolvers,
        vpn_active,
        goal,
        timeout_secs.unwrap_or(3),
    )
    .await)
}

#[tauri::command]
pub async fn run_e2e_probe(
    state: State<'_, AppState>,
    resolver_id: String,
    domains: Option<Vec<String>>,
) -> Result<DeepProbeReport, String> {
    let cat = state.store.effective_catalog();
    let prof = cat
        .resolvers
        .into_iter()
        .find(|r| r.id == resolver_id)
        .ok_or_else(|| format!("Unknown resolver: {resolver_id}"))?;
    Ok(run_deep_probe(&prof, &domains.unwrap_or_default(), 4).await)
}

#[tauri::command]
pub fn run_browser_audit() -> Vec<BrowserDnsFinding> {
    audit_installed_browsers()
}

#[tauri::command]
pub async fn run_captive_portal_check() -> CaptivePortalStatus {
    check_captive_portal().await
}

#[tauri::command]
pub async fn apply_resolver(
    state: State<'_, AppState>,
    resolver_id: String,
    target_mode: Option<TargetMode>,
    clean_nrpt: bool,
    dry_run: bool,
) -> Result<ApplyOutcome, String> {
    let cat = state.store.effective_catalog();
    let prof = cat
        .resolvers
        .into_iter()
        .find(|r| r.id == resolver_id)
        .ok_or_else(|| format!("Unknown resolver: {resolver_id}"))?;
    let mut settings = state.store.load_settings();
    let req = ApplyRequest {
        profile: prof.clone(),
        target_mode: target_mode.unwrap_or(settings.target_mode),
        encrypted_only: settings.encrypted_only_doh,
        enable_ipv6: settings.enable_ipv6_doh && prof.category != ResolverCategory::AiAccess,
        clean_nrpt,
        dry_run,
        override_loopback_ipv4: None,
    };

    let outcome = if dry_run || is_elevated() {
        execute_apply_request(&state.store, &req)
            .await
            .map_err(|e| e.to_string())?
    } else if is_service_pipe_reachable() {
        match send_service_command(&ServiceCommand::ApplyOsProfile { request: req })
            .await
            .map_err(|e| e.to_string())?
        {
            ServiceResponse::ApplyResult { outcome } => outcome,
            ServiceResponse::Error { message } => return Err(message),
            other => return Err(format!("Unexpected service reply: {other:?}")),
        }
    } else {
        let res = run_elevated_plan_async(ElevatedPlan::Apply { request: req }).await?;
        if !res.ok {
            return Err(res.message);
        }
        res.apply_outcome
            .ok_or_else(|| "Missing apply outcome".to_string())?
    };

    if !dry_run && outcome.success {
        settings.active_resolver_id = Some(prof.id);
        let _ = state.store.save_settings(&settings);
    }

    Ok(outcome)
}

#[tauri::command]
pub async fn panic_reset(state: State<'_, AppState>, dry_run: bool) -> Result<ApplyOutcome, String> {
    let outcome = if dry_run || is_elevated() {
        execute_panic_reset(&state.store, dry_run).map_err(|e| e.to_string())?
    } else if is_service_pipe_reachable() {
        match send_service_command(&ServiceCommand::PanicReset)
            .await
            .map_err(|e| e.to_string())?
        {
            ServiceResponse::ApplyResult { outcome } => outcome,
            ServiceResponse::Error { message } => return Err(message),
            other => return Err(format!("Unexpected service reply: {other:?}")),
        }
    } else {
        let res = run_elevated_plan_async(ElevatedPlan::PanicReset).await?;
        if !res.ok {
            return Err(res.message);
        }
        res.apply_outcome
            .ok_or_else(|| "Missing reset outcome".to_string())?
    };

    if !dry_run && outcome.success {
        let mut settings = state.store.load_settings();
        settings.active_resolver_id = None;
        let _ = state.store.save_settings(&settings);
    }
    Ok(outcome)
}

#[tauri::command]
pub async fn pause_for_captive_portal(
    state: State<'_, AppState>,
    minutes: u64,
) -> Result<ApplyOutcome, String> {
    let prev_resolver_id = state.store.load_settings().active_resolver_id;
    let outcome = panic_reset(state.clone(), false).await?;
    if let Some(ref bid) = outcome.backup_id {
        *state.captive_pause_backup_id.lock() = Some(bid.clone());
        *state.captive_pause_prev_resolver_id.lock() = prev_resolver_id;
        let store = state.store.clone();
        let pause_slot = Arc::clone(&state.captive_pause_backup_id);
        let prev_slot = Arc::clone(&state.captive_pause_prev_resolver_id);
        let bid_clone = bid.clone();
        let local_snap = store.load_backup(&bid_clone).ok();
        let wait_secs = minutes.clamp(1, 30) * 60;
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(wait_secs)).await;
            let (still_same, saved_prev) = {
                let mut g = pause_slot.lock();
                if g.as_deref() == Some(bid_clone.as_str()) {
                    *g = None;
                    let prev = prev_slot.lock().take();
                    (true, prev)
                } else {
                    (false, None)
                }
            };
            if still_same {
                let restored_ok = if is_service_pipe_reachable() {
                    matches!(
                        send_service_command(&ServiceCommand::RestoreBackup {
                            backup_id: bid_clone,
                            restore_nrpt: false,
                            snapshot: local_snap,
                        })
                        .await,
                        Ok(ServiceResponse::ApplyResult { outcome }) if outcome.success
                    )
                } else if is_elevated() {
                    let r = if let Some(ref snap) = local_snap {
                        execute_restore_backup_snapshot(snap, false)
                    } else {
                        execute_restore_backup(&store, &bid_clone, false)
                    };
                    matches!(r, Ok(outcome) if outcome.success)
                } else {
                    false
                };
                if restored_ok && saved_prev.is_some() {
                    let mut settings = store.load_settings();
                    settings.active_resolver_id = saved_prev;
                    let _ = store.save_settings(&settings);
                }
            }
        });
    }
    Ok(outcome)
}

#[tauri::command]
pub async fn resume_from_captive_pause(state: State<'_, AppState>) -> Result<ApplyOutcome, String> {
    let bid = state
        .captive_pause_backup_id
        .lock()
        .take()
        .ok_or_else(|| "Not currently paused".to_string())?;
    let prev_resolver_id = state.captive_pause_prev_resolver_id.lock().take();
    let store = state.store.clone();
    let outcome = restore_backup(state, bid, false).await?;
    if outcome.success && prev_resolver_id.is_some() {
        let mut settings = store.load_settings();
        settings.active_resolver_id = prev_resolver_id;
        let _ = store.save_settings(&settings);
    }
    Ok(outcome)
}

#[tauri::command]
pub async fn start_split_dns_proxy(state: State<'_, AppState>) -> Result<ProxyStats, String> {
    if !is_service_pipe_reachable() {
        return Err(
            "Install and start the optional DNSPlane Windows Service first to enable zero-UAC Split-DNS with reboot safety."
                .to_string(),
        );
    }
    let cat = state.store.effective_catalog();
    let rules = state.store.load_rules();
    let settings = state.store.load_settings();
    match send_service_command(&ServiceCommand::StartSplitProxy {
        resolvers: cat.resolvers,
        rules,
        default_upstream_id: settings.default_split_upstream_id,
        fallback_upstream_ids: settings.fallback_split_upstream_ids,
        bypass_lan: settings.bypass_lan_domains,
    })
    .await
    .map_err(|e| e.to_string())?
    {
        ServiceResponse::ProxyStatus { stats: Some(st) } => Ok(st),
        ServiceResponse::Error { message } => Err(message),
        other => Err(format!("Unexpected service reply: {other:?}")),
    }
}

#[tauri::command]
pub async fn stop_split_dns_proxy() -> Result<bool, String> {
    if !is_service_pipe_reachable() {
        return Ok(true);
    }
    match send_service_command(&ServiceCommand::StopSplitProxy)
        .await
        .map_err(|e| e.to_string())?
    {
        ServiceResponse::ProxyStatus { .. } | ServiceResponse::Ok { .. } => Ok(true),
        ServiceResponse::Error { message } => Err(message),
        other => Err(format!("Unexpected service reply: {other:?}")),
    }
}

#[tauri::command]
pub async fn get_query_log(limit: Option<usize>) -> Result<QueryLogPayload, String> {
    if !is_service_pipe_reachable() {
        return Ok(QueryLogPayload {
            events: vec![],
            paused: false,
        });
    }
    match send_service_command(&ServiceCommand::GetQueryLog {
        limit: limit.unwrap_or(200).min(500),
    })
    .await
    .map_err(|e| e.to_string())?
    {
        ServiceResponse::QueryLog { events, paused } => Ok(QueryLogPayload { events, paused }),
        ServiceResponse::Error { message } => Err(message),
        _ => Ok(QueryLogPayload {
            events: vec![],
            paused: false,
        }),
    }
}

#[tauri::command]
pub async fn set_query_log_paused(paused: bool) -> Result<(), String> {
    if !is_service_pipe_reachable() {
        return Ok(());
    }
    let _ = send_service_command(&ServiceCommand::SetQueryLogPaused { paused }).await;
    Ok(())
}

#[tauri::command]
pub async fn clear_query_log() -> Result<(), String> {
    if !is_service_pipe_reachable() {
        return Ok(());
    }
    let _ = send_service_command(&ServiceCommand::ClearQueryLog).await;
    Ok(())
}

#[tauri::command]
pub async fn clean_nrpt(state: State<'_, AppState>) -> Result<usize, String> {
    let doh = inspect_doh_summary();
    let overview = inspect_network_overview(&doh.registered_ipv6_ips).map_err(|e| e.to_string())?;
    let audit = audit_nrpt_rules();
    let _ = state.store.save_backup(BackupSnapshot {
        id: String::new(),
        label: "pre-nrpt-clean".to_string(),
        created_at: chrono::Utc::now(),
        adapters: overview.adapters,
        nrpt_rules: audit.rules,
    });

    if is_elevated() {
        clean_flagged_nrpt_rules().map_err(|e| e.to_string())
    } else if is_service_pipe_reachable() {
        match send_service_command(&ServiceCommand::CleanNrpt)
            .await
            .map_err(|e| e.to_string())?
        {
            ServiceResponse::NrptCleaned { removed } => Ok(removed),
            ServiceResponse::Error { message } => Err(message),
            _ => Ok(0),
        }
    } else {
        let res = run_elevated_plan_async(ElevatedPlan::CleanNrpt).await?;
        if !res.ok {
            return Err(res.message);
        }
        Ok(res.nrpt_cleaned.unwrap_or(0))
    }
}

#[tauri::command]
pub async fn list_backups(state: State<'_, AppState>) -> Result<Vec<BackupSnapshot>, String> {
    let mut list = state.store.list_backups().map_err(|e| e.to_string())?;
    if is_service_pipe_reachable()
        && let Ok(ServiceResponse::BackupList { backups }) =
            send_service_command(&ServiceCommand::ListBackups).await
    {
        let mut seen: HashSet<String> = list.iter().map(|b| b.id.clone()).collect();
        for b in backups {
            if seen.insert(b.id.clone()) {
                list.push(b);
            }
        }
        list.sort_by_key(|b| std::cmp::Reverse(b.created_at));
    }
    Ok(list)
}

#[tauri::command]
pub async fn restore_backup(
    state: State<'_, AppState>,
    backup_id: String,
    restore_nrpt: bool,
) -> Result<ApplyOutcome, String> {
    let local_snap = state.store.load_backup(&backup_id).ok();
    if is_elevated() {
        if let Some(ref snap) = local_snap {
            execute_restore_backup_snapshot(snap, restore_nrpt).map_err(|e| e.to_string())
        } else {
            execute_restore_backup(&state.store, &backup_id, restore_nrpt)
                .map_err(|e| e.to_string())
        }
    } else if is_service_pipe_reachable() {
        match send_service_command(&ServiceCommand::RestoreBackup {
            backup_id,
            restore_nrpt,
            snapshot: local_snap,
        })
        .await
        .map_err(|e| e.to_string())?
        {
            ServiceResponse::ApplyResult { outcome } => Ok(outcome),
            ServiceResponse::Error { message } => Err(message),
            other => Err(format!("Unexpected service reply: {other:?}")),
        }
    } else {
        let res = run_elevated_plan_async(ElevatedPlan::RestoreBackup {
            backup_id,
            restore_nrpt,
            snapshot: local_snap,
        })
        .await?;
        if !res.ok {
            return Err(res.message);
        }
        res.apply_outcome
            .ok_or_else(|| "Missing restore outcome".to_string())
    }
}

#[tauri::command]
pub async fn install_background_service() -> Result<ServiceInstallStatus, String> {
    if is_elevated() {
        install_service().map_err(|e| e.to_string())?;
    } else {
        let res = run_elevated_plan_async(ElevatedPlan::InstallService).await?;
        if !res.ok {
            return Err(res.message);
        }
    }
    Ok(query_service_status())
}

#[tauri::command]
pub async fn uninstall_background_service() -> Result<ServiceInstallStatus, String> {
    if is_elevated() {
        uninstall_service().map_err(|e| e.to_string())?;
    } else {
        let res = run_elevated_plan_async(ElevatedPlan::UninstallService).await?;
        if !res.ok {
            return Err(res.message);
        }
    }
    Ok(query_service_status())
}

#[tauri::command]
pub fn export_user_config(state: State<'_, AppState>) -> UserBundle {
    state.store.export_bundle()
}

#[tauri::command]
pub fn import_user_config(state: State<'_, AppState>, bundle: UserBundle) -> Result<(), String> {
    state.store.import_bundle(&bundle).map_err(|e| e.to_string())
}
