use crate::privileged::{
    available_backups, dispatch_apply, dispatch_clean_nrpt, dispatch_install_service,
    dispatch_panic_reset, dispatch_uninstall_service, execute_browser_policy,
    restore_available_backup,
};
use dnsplane_core::catalog_sync::sync_catalog_from_url;
use dnsplane_core::model::{
    AppSettings, BackupSnapshot, Language, ResolverCatalog, ResolverCategory, SplitDnsRule,
    TargetMode, UserBundle,
};
use dnsplane_core::personal_doh::{PersonalProvider, build_personal_resolver};
use dnsplane_core::store::ConfigStore;
use dnsplane_core::update_check::{
    ReleaseUpdateInfo, StagedUpdateInfo, UpdateProgressEvent, check_github_release,
    download_and_stage_update,
};
use dnsplane_probe::{
    AvailabilityMatrix, BrowserDnsFinding, BrowserPolicyAction, CaptivePortalStatus,
    DeepProbeReport, ProbeGoal, audit_installed_browsers, check_captive_portal,
    run_availability_matrix, run_deep_probe,
};
use dnsplane_proxy::{ProxyStats, QueryEvent};
use dnsplane_win::{
    ApplyOutcome, ApplyRequest, DohStatusSummary, NetworkOverview, NrptAuditReport, ServiceCommand,
    ServiceInstallStatus, ServiceResponse, audit_nrpt_rules, inspect_doh_summary,
    inspect_network_overview, is_service_pipe_reachable, open_https_url_in_browser,
    query_service_status, send_service_command,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{Emitter, State};
use tokio::sync::Mutex;

pub struct AppState {
    pub store: ConfigStore,
    pub captive_pause: Arc<Mutex<Option<CaptivePause>>>,
    pub captive_op_lock: Mutex<()>,
    pub save_rules_lock: Mutex<()>,
    pub staged_update: Arc<Mutex<Option<StagedUpdateInfo>>>,
    pub tray_visible: Arc<AtomicBool>,
}

pub struct CaptivePause {
    backup_id: String,
    resolver_id: Option<String>,
    restart_proxy: bool,
}

impl CaptivePause {
    async fn resume(&self, store: &ConfigStore) -> Result<ApplyOutcome, String> {
        let mut outcome = restore_available_backup(store, self.backup_id.clone(), false)
            .await
            .map_err(|e| e.to_string())?;
        if !outcome.success {
            return Err(outcome.error.unwrap_or_else(|| "Restore failed".into()));
        }
        let mut settings = store.load_settings();
        settings.active_resolver_id = self.resolver_id.clone();
        store.save_settings(&settings).map_err(|e| e.to_string())?;

        if self.restart_proxy && is_service_pipe_reachable() {
            let cat = store.effective_catalog();
            let rules = store.load_rules();
            let restart_res = send_service_command(&ServiceCommand::StartSplitProxy {
                resolvers: cat.resolvers,
                rules,
                default_upstream_id: settings.default_split_upstream_id,
                fallback_upstream_ids: settings.fallback_split_upstream_ids,
                bypass_lan: settings.bypass_lan_domains,
                target_mode: settings.target_mode,
            })
            .await;
            match restart_res {
                Ok(ServiceResponse::ProxyStatus { stats: Some(_) }) => {}
                Ok(ServiceResponse::Error { message }) => {
                    outcome.warnings.push(format!(
                        "Restored DNS, but could not restart Split-DNS proxy: {message}"
                    ));
                }
                Ok(other) => {
                    outcome.warnings.push(format!(
                        "Restored DNS, but got unexpected Split-DNS restart reply: {other:?}"
                    ));
                }
                Err(e) => {
                    outcome.warnings.push(format!(
                        "Restored DNS, but could not restart Split-DNS proxy: {e}"
                    ));
                }
            }
        }
        Ok(outcome)
    }
}

async fn sync_tray_async(
    app: &tauri::AppHandle,
    tray_visible: &AtomicBool,
    enabled: bool,
    lang: Language,
) {
    let app_for_main = app.clone();
    let (tx, rx) = tokio::sync::oneshot::channel();
    if app
        .run_on_main_thread(move || {
            let visible = crate::tray::sync_tray(&app_for_main, enabled, lang).unwrap_or(false);
            let _ = tx.send(visible);
        })
        .is_ok()
        && let Ok(visible) = rx.await
    {
        tray_visible.store(visible, Ordering::SeqCst);
    }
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
    let captive_paused = state.captive_pause.lock().await.is_some();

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
pub async fn save_settings(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    mut settings: AppSettings,
) -> Result<AppSettings, String> {
    settings.settings_version = settings.settings_version.max(2);
    state
        .store
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;

    sync_tray_async(
        &app,
        &state.tray_visible,
        settings.close_to_tray,
        settings.language,
    )
    .await;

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
    let _save = state.save_rules_lock.lock().await;
    state.store.save_rules(&rules).map_err(|e| e.to_string())?;
    let service = query_service_status();
    if service.running || service.pipe_reachable {
        let cat = state.store.effective_catalog();
        let settings = state.store.load_settings();
        let response = send_service_command(&ServiceCommand::ReloadSplitRules {
            resolvers: cat.resolvers,
            rules: rules.clone(),
            default_upstream_id: settings.default_split_upstream_id,
            fallback_upstream_ids: settings.fallback_split_upstream_ids,
            bypass_lan: settings.bypass_lan_domains,
        })
        .await
        .map_err(|e| format!("Rules saved. Could not confirm proxy reload: {e}"))?;
        match response {
            ServiceResponse::ProxyStatus { .. } => {}
            ServiceResponse::Error { message } => {
                return Err(format!("Rules saved. Proxy reload failed: {message}"));
            }
            _ => return Err("Rules saved. Unexpected proxy reload response".into()),
        }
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
    Ok(run_availability_matrix(&cat.resolvers, vpn_active, goal, timeout_secs.unwrap_or(3)).await)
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
pub async fn set_browser_dns_policy(
    state: State<'_, AppState>,
    browser_id: String,
    mode: String,
    resolver_id: Option<String>,
    doh_url: Option<String>,
) -> Result<Vec<BrowserDnsFinding>, String> {
    let action = match mode.trim().to_ascii_lowercase().as_str() {
        "apply-doh" | "apply" => {
            let resolved_url = if let Some(url) = doh_url.filter(|s| !s.trim().is_empty()) {
                url
            } else if let Some(res_id) = resolver_id.filter(|s| !s.trim().is_empty()) {
                let cat = state.store.effective_catalog();
                cat.resolvers
                    .into_iter()
                    .find(|r| r.id.eq_ignore_ascii_case(&res_id))
                    .map(|r| r.doh_url)
                    .ok_or_else(|| format!("Unknown resolver: {res_id}"))?
            } else {
                return Err("Missing resolverId or dohUrl for apply-doh".to_string());
            };
            BrowserPolicyAction::ApplyDoh {
                doh_url: resolved_url,
            }
        }
        "follow-system-dns" | "follow-os" | "off" => BrowserPolicyAction::FollowSystemDns,
        "reset-policy" | "reset" => BrowserPolicyAction::ResetPolicy,
        other => {
            return Err(format!(
                "Unknown browser policy mode '{other}' (expected apply-doh | follow-system-dns | reset-policy)"
            ));
        }
    };

    execute_browser_policy(browser_id, action)
        .await
        .map_err(|e| e.to_string())?;
    Ok(audit_installed_browsers())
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

    let outcome = dispatch_apply(&state.store, req)
        .await
        .map_err(|e| e.to_string())?;

    if !dry_run && outcome.success {
        settings.active_resolver_id = Some(prof.id);
        let _ = state.store.save_settings(&settings);
    }

    Ok(outcome)
}

#[tauri::command]
pub async fn panic_reset(
    state: State<'_, AppState>,
    dry_run: bool,
) -> Result<ApplyOutcome, String> {
    let outcome = dispatch_panic_reset(&state.store, dry_run)
        .await
        .map_err(|e| e.to_string())?;

    if !dry_run && outcome.success {
        let mut settings = state.store.load_settings();
        settings.active_resolver_id = None;
        let _ = state.store.save_settings(&settings);
    }
    Ok(outcome)
}

#[tauri::command]
pub async fn pause_for_captive_portal(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    minutes: u64,
) -> Result<ApplyOutcome, String> {
    let _op = state.captive_op_lock.lock().await;
    if state.captive_pause.lock().await.is_some() {
        return Err("Already paused".into());
    }

    let mut proxy_was_running = false;
    if is_service_pipe_reachable() {
        if let Ok(ServiceResponse::ProxyStatus { stats: Some(st) }) =
            send_service_command(&ServiceCommand::GetProxyStatus).await
            && st.running
        {
            proxy_was_running = true;
        }
        if proxy_was_running {
            // Stop the Split-DNS proxy cleanly first (restoring pre-split-proxy) so
            // pre-panic-reset never snapshots dead 127.0.0.53.
            match send_service_command(&ServiceCommand::StopSplitProxy)
                .await
                .map_err(|e| e.to_string())?
            {
                ServiceResponse::ProxyStatus { .. } | ServiceResponse::Ok { .. } => {}
                ServiceResponse::Error { message } => return Err(message),
                other => return Err(format!("Unexpected service reply: {other:?}")),
            }
        }
    }

    let resolver_id = state.store.load_settings().active_resolver_id;
    let outcome = panic_reset(state.clone(), false).await?;
    let backup_id = outcome
        .backup_id
        .clone()
        .ok_or("No backup for captive pause")?;
    *state.captive_pause.lock().await = Some(CaptivePause {
        backup_id: backup_id.clone(),
        resolver_id,
        restart_proxy: proxy_was_running,
    });

    let app_handle = app.clone();
    let store = state.store.clone();
    let pause = Arc::clone(&state.captive_pause);
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(minutes.clamp(1, 30) * 60)).await;
        let saved = {
            let mut slot = pause.lock().await;
            if slot.as_ref().is_some_and(|s| s.backup_id == backup_id) {
                slot.take()
            } else {
                None
            }
        };
        if let Some(saved) = saved {
            let _ = saved.resume(&store).await;
            let _ = app_handle.emit("status-changed", ());
        }
    });
    Ok(outcome)
}

#[tauri::command]
pub async fn resume_from_captive_pause(state: State<'_, AppState>) -> Result<ApplyOutcome, String> {
    let _op = state.captive_op_lock.lock().await;
    let pause = state
        .captive_pause
        .lock()
        .await
        .take()
        .ok_or("Not currently paused")?;
    match pause.resume(&state.store).await {
        Ok(outcome) => Ok(outcome),
        Err(err) => {
            *state.captive_pause.lock().await = Some(pause);
            Err(err)
        }
    }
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
        target_mode: settings.target_mode,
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
    match send_service_command(&ServiceCommand::SetQueryLogPaused { paused })
        .await
        .map_err(|e| e.to_string())?
    {
        ServiceResponse::Ok { .. } => Ok(()),
        ServiceResponse::Error { message } => Err(message),
        other => Err(format!("Unexpected service reply: {other:?}")),
    }
}

#[tauri::command]
pub async fn clear_query_log() -> Result<(), String> {
    if !is_service_pipe_reachable() {
        return Ok(());
    }
    match send_service_command(&ServiceCommand::ClearQueryLog)
        .await
        .map_err(|e| e.to_string())?
    {
        ServiceResponse::Ok { .. } => Ok(()),
        ServiceResponse::Error { message } => Err(message),
        other => Err(format!("Unexpected service reply: {other:?}")),
    }
}

#[tauri::command]
pub async fn clean_nrpt(state: State<'_, AppState>) -> Result<usize, String> {
    let doh = inspect_doh_summary();
    let overview = inspect_network_overview(&doh.registered_ipv6_ips).map_err(|e| e.to_string())?;
    let audit = audit_nrpt_rules();
    state
        .store
        .save_backup(BackupSnapshot {
            id: String::new(),
            label: "pre-nrpt-clean".to_string(),
            created_at: chrono::Utc::now(),
            adapters: overview.adapters,
            nrpt_rules: audit.rules,
        })
        .map_err(|e| format!("Could not save backup before NRPT cleanup: {e}"))?;

    dispatch_clean_nrpt().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_backups(state: State<'_, AppState>) -> Result<Vec<BackupSnapshot>, String> {
    available_backups(&state.store)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn restore_backup(
    state: State<'_, AppState>,
    backup_id: String,
    restore_nrpt: bool,
) -> Result<ApplyOutcome, String> {
    restore_available_backup(&state.store, backup_id, restore_nrpt)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn install_background_service() -> Result<ServiceInstallStatus, String> {
    dispatch_install_service()
        .await
        .map_err(|e| e.to_string())?;
    Ok(query_service_status())
}

#[tauri::command]
pub async fn uninstall_background_service() -> Result<ServiceInstallStatus, String> {
    dispatch_uninstall_service()
        .await
        .map_err(|e| e.to_string())?;
    Ok(query_service_status())
}

#[tauri::command]
pub fn export_user_config(state: State<'_, AppState>) -> UserBundle {
    state.store.export_bundle()
}

#[tauri::command]
pub async fn import_user_config(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    bundle: UserBundle,
) -> Result<(), String> {
    state
        .store
        .import_bundle(&bundle)
        .map_err(|e| e.to_string())?;
    sync_tray_async(
        &app,
        &state.tray_visible,
        bundle.settings.close_to_tray,
        bundle.settings.language,
    )
    .await;
    if is_service_pipe_reachable() {
        let cat = state.store.effective_catalog();
        let _ = send_service_command(&ServiceCommand::ReloadSplitRules {
            resolvers: cat.resolvers,
            rules: bundle.split_rules,
            default_upstream_id: bundle.settings.default_split_upstream_id,
            fallback_upstream_ids: bundle.settings.fallback_split_upstream_ids,
            bypass_lan: bundle.settings.bypass_lan_domains,
        })
        .await;
    }
    Ok(())
}

#[tauri::command]
pub async fn check_app_update() -> Result<ReleaseUpdateInfo, String> {
    check_github_release(env!("CARGO_PKG_VERSION"))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn download_app_update(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<StagedUpdateInfo, String> {
    let updates_root = state.store.root_dir().join("updates");
    let app_for_progress = app.clone();
    match download_and_stage_update(env!("CARGO_PKG_VERSION"), &updates_root, move |evt| {
        let _ = app_for_progress.emit("update-progress", &evt);
    })
    .await
    {
        Ok(staged) => {
            *state.staged_update.lock().await = Some(staged.clone());
            Ok(staged)
        }
        Err(err) => {
            let msg = err.to_string();
            let _ = app.emit(
                "update-progress",
                UpdateProgressEvent {
                    status: "error".to_string(),
                    version: String::new(),
                    downloaded_bytes: 0,
                    total_bytes: None,
                    percent: None,
                    message: Some(msg.clone()),
                },
            );
            Err(msg)
        }
    }
}

#[tauri::command]
pub async fn install_downloaded_update(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let staged = state
        .staged_update
        .lock()
        .await
        .clone()
        .ok_or_else(|| "No downloaded update is ready to install".to_string())?;
    let restart_service = query_service_status().running;
    crate::updater::launch_staged_update_installer(&staged, restart_service)
        .map_err(|e| e.to_string())?;
    crate::save_main_window_bounds(&app);
    crate::tray::remove_tray(&app);
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn open_release_url(url: String) -> Result<(), String> {
    open_https_url_in_browser(&url).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn start_window_drag(window: tauri::WebviewWindow) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
        let pressed = unsafe { (GetAsyncKeyState(i32::from(VK_LBUTTON)) as u16 & 0x8000) != 0 };
        if !pressed {
            return Ok(());
        }
    }
    window.start_dragging().map_err(|e| e.to_string())
}
