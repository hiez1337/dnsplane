use crate::adapters::inspect_network_overview;
use crate::doh::inspect_doh_summary;
use crate::nrpt::clean_flagged_nrpt_rules;
use crate::pipe_ipc::{
    MAX_IPC_REQUEST_BYTES, ServiceCommand, ServiceResponse, create_secure_pipe_server,
};
use crate::switcher::{
    ApplyRequest, execute_apply_request, execute_panic_reset, execute_restore_backup,
};
use anyhow::{Context, Result};
use dnsplane_core::model::{ResolverCategory, ResolverProfile, TrustTier};
use dnsplane_core::store::ConfigStore;
use dnsplane_proxy::server::start_split_proxy_with_loopback_v6;
use dnsplane_proxy::{ProxyConfig, ProxyHandle, pick_free_loopback_ip};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{Mutex as AsyncMutex, watch};
use windows_service::service::{
    ServiceAccess, ServiceAction, ServiceActionType, ServiceControl, ServiceControlAccept,
    ServiceErrorControl, ServiceExitCode, ServiceFailureActions, ServiceFailureResetPeriod,
    ServiceInfo, ServiceStartType, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

pub const SERVICE_NAME: &str = "DNSPlaneService";
pub const SERVICE_DISPLAY_NAME: &str = "DNSPlane Encrypted DNS & Split-DNS Service";
const IPC_READ_TIMEOUT: Duration = Duration::from_secs(10);

type ActiveProxySlot = Arc<AsyncMutex<Option<(ProxyHandle, Option<String>)>>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceInstallStatus {
    pub installed: bool,
    pub running: bool,
    pub state_label: String,
    pub pipe_reachable: bool,
}

pub fn query_service_status() -> ServiceInstallStatus {
    let pipe_reachable = crate::pipe_ipc::is_service_pipe_reachable();
    let Ok(manager) = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
    else {
        return ServiceInstallStatus {
            installed: false,
            running: false,
            state_label: "Unknown".to_string(),
            pipe_reachable,
        };
    };
    let Ok(svc) = manager.open_service(SERVICE_NAME, ServiceAccess::QUERY_STATUS) else {
        return ServiceInstallStatus {
            installed: false,
            running: false,
            state_label: "Not Installed".to_string(),
            pipe_reachable,
        };
    };
    match svc.query_status() {
        Ok(st) => {
            let running = st.current_state == ServiceState::Running;
            ServiceInstallStatus {
                installed: true,
                running,
                state_label: format!("{:?}", st.current_state),
                pipe_reachable,
            }
        }
        Err(_) => ServiceInstallStatus {
            installed: true,
            running: false,
            state_label: "Unknown".to_string(),
            pipe_reachable,
        },
    }
}

/// Installs the single `dnsplane.exe --service` binary as an auto-starting Windows Service
/// with SCM auto-recovery (restart after 1s / 3s / 5s) so a crash never leaves dead DNS.
pub fn install_service() -> Result<()> {
    let exe = std::env::current_exe().context("cannot determine dnsplane.exe path")?;
    let manager = ServiceManager::local_computer(
        None::<&str>,
        ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
    )
    .context("failed to open Windows Service Control Manager (requires Administrator)")?;

    let info = ServiceInfo {
        name: OsString::from(SERVICE_NAME),
        display_name: OsString::from(SERVICE_DISPLAY_NAME),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: exe,
        launch_arguments: vec![OsString::from("--service")],
        dependencies: vec![],
        account_name: None, // LocalSystem
        account_password: None,
    };

    let svc = match manager.open_service(
        SERVICE_NAME,
        ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::QUERY_STATUS,
    ) {
        Ok(existing) => {
            existing.change_config(&info)?;
            existing
        }
        Err(_) => manager.create_service(
            &info,
            ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::QUERY_STATUS,
        )?,
    };

    // Configure SCM auto-recovery: restart at 1s, 3s, 5s.
    let recovery = ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(3600)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![
            ServiceAction {
                action_type: ServiceActionType::Restart,
                delay: Duration::from_secs(1),
            },
            ServiceAction {
                action_type: ServiceActionType::Restart,
                delay: Duration::from_secs(3),
            },
            ServiceAction {
                action_type: ServiceActionType::Restart,
                delay: Duration::from_secs(5),
            },
        ]),
    };
    let _ = svc.update_failure_actions(recovery);
    let _ = svc.set_description(
        "Manages encrypted DoH/DoT Split-DNS routing and safe DNS transitions for DNSPlane.",
    );

    if svc
        .query_status()
        .map(|s| s.current_state != ServiceState::Running)
        .unwrap_or(true)
    {
        svc.start(&[] as &[&str])
            .context("failed to start DNSPlaneService")?;
    }
    Ok(())
}

pub fn uninstall_service() -> Result<()> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
        .context("failed to open SCM (requires Administrator)")?;
    if let Ok(svc) = manager.open_service(
        SERVICE_NAME,
        ServiceAccess::STOP | ServiceAccess::DELETE | ServiceAccess::QUERY_STATUS,
    ) {
        let _ = svc.stop();
        for _ in 0..20 {
            if svc
                .query_status()
                .is_ok_and(|st| st.current_state == ServiceState::Stopped)
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        svc.delete().context("failed to delete DNSPlaneService")?;
    }
    Ok(())
}

windows_service::define_windows_service!(ffi_service_main, service_main_entry);

pub fn run_windows_service() -> Result<()> {
    windows_service::service_dispatcher::start(SERVICE_NAME, ffi_service_main)
        .context("failed to start Windows Service dispatcher")?;
    Ok(())
}

fn service_main_entry(_args: Vec<OsString>) {
    if let Err(e) = run_service_runtime() {
        tracing::error!("DNSPlaneService exited with error: {e}");
    }
}

fn run_service_runtime() -> Result<()> {
    let (stop_tx, stop_rx) = watch::channel(false);
    let stop_tx_handler = stop_tx.clone();

    let status_handle =
        service_control_handler::register(SERVICE_NAME, move |control| match control {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                let _ = stop_tx_handler.send(true);
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        })?;

    status_handle.set_service_status(ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: ServiceState::Running,
        controls_accepted: ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: Duration::default(),
        process_id: None,
    })?;

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    let profile = std::env::var_os("LOCALAPPDATA")
        .filter(|p| !p.is_empty())
        .context("LocalSystem profile is unavailable")?;
    let store = ConfigStore::new(std::path::PathBuf::from(profile).join("DNSPlane"))?;
    rt.block_on(async move {
        let active_proxy: ActiveProxySlot = Arc::new(AsyncMutex::new(None));
        let mut stop_rx_loop = stop_rx;

        let mut first = true;
        loop {
            let server = match create_secure_pipe_server(first) {
                Ok(s) => {
                    first = false;
                    s
                }
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    if *stop_rx_loop.borrow() {
                        break;
                    }
                    continue;
                }
            };

            tokio::select! {
                _ = stop_rx_loop.changed() => {
                    if *stop_rx_loop.borrow() {
                        break;
                    }
                }
                connected = server.connect() => {
                    if connected.is_ok() {
                        let st_store = store.clone();
                        let st_proxy = Arc::clone(&active_proxy);
                        tokio::spawn(async move {
                            handle_pipe_client(server, st_store, st_proxy).await;
                        });
                    }
                }
            }
        }

        // Graceful shutdown: restore pre-proxy adapter DNS first, then stop Split-DNS proxy so reboot never breaks internet.
        let old = active_proxy.lock().await.take();
        if let Some((handle, backup_id)) = old {
            if let Some(bid) = backup_id {
                let _ = execute_restore_backup(&store, &bid, false);
            }
            handle.stop().await;
        }
    });

    status_handle.set_service_status(ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: ServiceState::Stopped,
        controls_accepted: ServiceControlAccept::empty(),
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: Duration::default(),
        process_id: None,
    })?;

    Ok(())
}

async fn handle_pipe_client(
    pipe: tokio::net::windows::named_pipe::NamedPipeServer,
    store: ConfigStore,
    active_proxy: ActiveProxySlot,
) {
    let (read_half, mut write_half) = tokio::io::split(pipe);
    let mut reader = BufReader::new(read_half.take(MAX_IPC_REQUEST_BYTES + 1));
    let mut line = String::new();
    match tokio::time::timeout(IPC_READ_TIMEOUT, reader.read_line(&mut line)).await {
        Ok(Ok(0)) | Err(_) => return,
        Ok(Err(_)) => return,
        Ok(Ok(_)) => {}
    }

    let response = if line.len() as u64 > MAX_IPC_REQUEST_BYTES {
        ServiceResponse::Error {
            message: format!(
                "IPC request exceeds {} byte safety limit",
                MAX_IPC_REQUEST_BYTES
            ),
        }
    } else if line.trim().is_empty() {
        return;
    } else {
        match serde_json::from_str::<ServiceCommand>(&line) {
            Ok(cmd) => dispatch_service_command(cmd, &store, &active_proxy).await,
            Err(e) => ServiceResponse::Error {
                message: format!("invalid service command: {e}"),
            },
        }
    };

    if let Ok(mut out) = serde_json::to_string(&response) {
        out.push('\n');
        let _ = write_half.write_all(out.as_bytes()).await;
        let _ = write_half.flush().await;
    }
}

async fn dispatch_service_command(
    cmd: ServiceCommand,
    store: &ConfigStore,
    active_proxy: &ActiveProxySlot,
) -> ServiceResponse {
    match cmd {
        ServiceCommand::GetProxyStatus => {
            let stats = active_proxy.lock().await.as_ref().map(|(h, _)| h.stats());
            ServiceResponse::ProxyStatus { stats }
        }
        ServiceCommand::GetQueryLog { limit } => {
            let guard = active_proxy.lock().await;
            if let Some((h, _)) = guard.as_ref() {
                ServiceResponse::QueryLog {
                    events: h.recent_queries(limit),
                    paused: h.query_log().is_paused(),
                }
            } else {
                ServiceResponse::QueryLog {
                    events: vec![],
                    paused: false,
                }
            }
        }
        ServiceCommand::ClearQueryLog => {
            if let Some((h, _)) = active_proxy.lock().await.as_ref() {
                h.query_log().clear();
            }
            ServiceResponse::Ok {
                message: "Query log cleared".to_string(),
            }
        }
        ServiceCommand::SetQueryLogPaused { paused } => {
            if let Some((h, _)) = active_proxy.lock().await.as_ref() {
                h.query_log().set_paused(paused);
            }
            ServiceResponse::Ok {
                message: format!("Query log paused={paused}"),
            }
        }
        ServiceCommand::ApplyOsProfile { request } => {
            if !request.dry_run {
                let prev = active_proxy.lock().await.take();
                if let Some((handle, backup_id)) = prev {
                    if let Some(bid) = backup_id {
                        let _ = execute_restore_backup(store, &bid, false);
                    }
                    handle.stop().await;
                }
            }
            match execute_apply_request(store, &request).await {
                Ok(outcome) => ServiceResponse::ApplyResult { outcome },
                Err(e) => ServiceResponse::Error {
                    message: e.to_string(),
                },
            }
        }
        ServiceCommand::StartSplitProxy {
            resolvers,
            rules,
            default_upstream_id,
            fallback_upstream_ids,
            bypass_lan,
            target_mode,
        } => {
            let mut slot = active_proxy.lock().await;
            if let Some((h, _)) = slot.as_ref() {
                h.reload_rules(
                    resolvers,
                    rules,
                    default_upstream_id,
                    fallback_upstream_ids,
                    bypass_lan,
                );
                return ServiceResponse::ProxyStatus {
                    stats: Some(h.stats()),
                };
            }
            let lb_ip = match pick_free_loopback_ip(53) {
                Ok(ip) => ip,
                Err(e) => {
                    return ServiceResponse::Error {
                        message: e.to_string(),
                    };
                }
            };
            let doh_sum = inspect_doh_summary();
            let network = match inspect_network_overview(&doh_sum.registered_ipv6_ips) {
                Ok(network) => network,
                Err(error) => {
                    return ServiceResponse::Error {
                        message: error.to_string(),
                    };
                }
            };
            let listen_v6 = crate::switcher::select_target_adapters(&network.adapters, target_mode)
                .iter()
                .any(|adapter| adapter.ipv6_enabled);
            let lan_gw = network
                .default_gateway_ipv4
                .and_then(|ip| ip.parse::<IpAddr>().ok())
                .map(|ip| SocketAddr::new(ip, 53));

            let cfg = ProxyConfig {
                bind_addr: SocketAddr::new(IpAddr::V4(lb_ip), 53),
                resolvers,
                rules,
                default_upstream_id,
                fallback_upstream_ids,
                bypass_lan,
                lan_upstream: lan_gw,
                upstream_timeout_ms: 1500,
            };

            let handle = match start_split_proxy_with_loopback_v6(cfg, listen_v6).await {
                Ok(h) => h,
                Err(e) => {
                    return ServiceResponse::Error {
                        message: e.to_string(),
                    };
                }
            };

            let dummy_profile = ResolverProfile {
                id: "local-split-proxy".to_string(),
                name: "DNSPlane Local Split-DNS".to_string(),
                provider: "DNSPlane".to_string(),
                icon_id: "custom".to_string(),
                category: ResolverCategory::Custom,
                ipv4: vec![lb_ip.to_string()],
                ipv6: vec![],
                doh_url: "https://localhost/dns-query".to_string(),
                dot_host: None,
                requires_http2: false,
                dynamic_bootstrap: false,
                trust_tier: TrustTier::CleanPublic,
                summary_en: String::new(),
                summary_ru: String::new(),
                trust_note_en: None,
                trust_note_ru: None,
                tags: vec![],
                builtin: true,
            };

            let apply_req = ApplyRequest {
                profile: dummy_profile,
                target_mode,
                encrypted_only: false,
                enable_ipv6: listen_v6,
                clean_nrpt: false,
                dry_run: false,
                override_loopback_ipv4: Some(lb_ip.to_string()),
            };

            match execute_apply_request(store, &apply_req).await {
                Ok(outcome) => {
                    let bid = outcome.backup_id.clone();
                    let stats = handle.stats();
                    *slot = Some((handle, bid));
                    ServiceResponse::ProxyStatus { stats: Some(stats) }
                }
                Err(e) => {
                    handle.stop().await;
                    ServiceResponse::Error {
                        message: format!(
                            "Proxy started on {lb_ip}:53 but adapter switch failed: {e}"
                        ),
                    }
                }
            }
        }
        ServiceCommand::ReloadSplitRules {
            resolvers,
            rules,
            default_upstream_id,
            fallback_upstream_ids,
            bypass_lan,
        } => {
            let guard = active_proxy.lock().await;
            if let Some((h, _)) = guard.as_ref() {
                h.reload_rules(
                    resolvers,
                    rules,
                    default_upstream_id,
                    fallback_upstream_ids,
                    bypass_lan,
                );
                ServiceResponse::ProxyStatus {
                    stats: Some(h.stats()),
                }
            } else {
                ServiceResponse::ProxyStatus { stats: None }
            }
        }
        ServiceCommand::StopSplitProxy => {
            let mut slot = active_proxy.lock().await;
            if let Some((_, Some(id))) = slot.as_ref()
                && let Err(error) = execute_restore_backup(store, id, false)
            {
                return ServiceResponse::Error {
                    message: format!(
                        "Could not restore DNS from {id}. Proxy is still running: {error}"
                    ),
                };
            }
            if let Some((handle, _)) = slot.take() {
                handle.stop().await;
            }
            ServiceResponse::ProxyStatus { stats: None }
        }
        ServiceCommand::CleanNrpt => match clean_flagged_nrpt_rules() {
            Ok(removed) => ServiceResponse::NrptCleaned { removed },
            Err(e) => ServiceResponse::Error {
                message: e.to_string(),
            },
        },
        ServiceCommand::PanicReset => {
            let prev = active_proxy.lock().await.take();
            if let Some((_, Some(ref bid))) = prev {
                let _ = execute_restore_backup(store, bid, false);
            }
            let res = execute_panic_reset(store, false);
            if let Some((handle, _)) = prev {
                handle.stop().await;
            }
            match res {
                Ok(outcome) => ServiceResponse::ApplyResult { outcome },
                Err(e) => ServiceResponse::Error {
                    message: e.to_string(),
                },
            }
        }
        ServiceCommand::ListBackups => match store.list_backups() {
            Ok(mut backups) => {
                for backup in &mut backups {
                    for adapter in &mut backup.adapters {
                        adapter.doh_templates = None;
                    }
                }
                ServiceResponse::BackupList { backups }
            }
            Err(e) => ServiceResponse::Error {
                message: e.to_string(),
            },
        },
        ServiceCommand::RestoreBackup(request) => {
            let prev = active_proxy.lock().await.take();
            if let Some((handle, _)) = prev {
                handle.stop().await;
            }
            let res = execute_restore_backup(store, &request.backup_id, request.restore_nrpt);
            match res {
                Ok(outcome) => ServiceResponse::ApplyResult { outcome },
                Err(e) => ServiceResponse::Error {
                    message: e.to_string(),
                },
            }
        }
    }
}
