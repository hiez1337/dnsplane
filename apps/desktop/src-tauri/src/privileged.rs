use anyhow::{Context, Result, bail};
use dnsplane_core::model::BackupSnapshot;
use dnsplane_core::store::ConfigStore;
use dnsplane_probe::{BrowserPolicyAction, apply_browser_policy, validate_browser_policy};
use dnsplane_win::pipe_ipc::RestoreBackupRequest;
use dnsplane_win::{
    ApplyOutcome, ApplyRequest, ServiceCommand, ServiceResponse, clean_flagged_nrpt_rules,
    execute_apply_request, execute_panic_reset, execute_restore_backup,
    execute_restore_backup_snapshot, install_service, is_elevated, is_service_pipe_reachable,
    query_service_status, run_elevated_apply_plan, send_service_command, uninstall_service,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

const ELEVATED_PLAN_TIMEOUT: Duration = Duration::from_secs(30);

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub enum ElevatedPlan {
    Apply {
        request: ApplyRequest,
    },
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

async fn run_elevated_plan_async(plan: ElevatedPlan) -> Result<ElevatedResult> {
    tokio::task::spawn_blocking(move || run_elevated_apply_plan(&plan, ELEVATED_PLAN_TIMEOUT))
        .await
        .context("elevated helper task failed")?
}

/// Stops any Split-DNS proxy currently managed by DNSPlaneService so local elevated
/// operations never leave a stale proxy running or clobbering DNS on reboot.
pub async fn stop_service_proxy_if_running() -> Result<()> {
    if !is_service_pipe_reachable() {
        return Ok(());
    }
    match send_service_command(&ServiceCommand::StopSplitProxy).await? {
        ServiceResponse::ProxyStatus { .. } | ServiceResponse::Ok { .. } => Ok(()),
        ServiceResponse::Error { message } => bail!(message),
        other => bail!("Unexpected service reply while stopping proxy: {other:?}"),
    }
}

pub async fn dispatch_apply(store: &ConfigStore, req: ApplyRequest) -> Result<ApplyOutcome> {
    if req.dry_run {
        return execute_apply_request(store, &req).await;
    }
    if is_elevated() {
        let _ = stop_service_proxy_if_running().await;
        return execute_apply_request(store, &req).await;
    }
    if is_service_pipe_reachable() {
        return match send_service_command(&ServiceCommand::ApplyOsProfile { request: req }).await? {
            ServiceResponse::ApplyResult { mut outcome } => {
                outcome.backup_id = outcome.backup_id.map(|id| format!("service:{id}"));
                Ok(outcome)
            }
            ServiceResponse::Error { message } => bail!(message),
            other => bail!("Unexpected service reply: {other:?}"),
        };
    }
    let res = run_elevated_plan_async(ElevatedPlan::Apply { request: req }).await?;
    if !res.ok {
        bail!(res.message);
    }
    res.apply_outcome.context("Missing apply outcome")
}

pub async fn dispatch_panic_reset(store: &ConfigStore, dry_run: bool) -> Result<ApplyOutcome> {
    if dry_run {
        return execute_panic_reset(store, true);
    }
    if is_elevated() {
        let _ = stop_service_proxy_if_running().await;
        return execute_panic_reset(store, false);
    }
    if is_service_pipe_reachable() {
        return match send_service_command(&ServiceCommand::PanicReset).await? {
            ServiceResponse::ApplyResult { mut outcome } => {
                outcome.backup_id = outcome.backup_id.map(|id| format!("service:{id}"));
                Ok(outcome)
            }
            ServiceResponse::Error { message } => bail!(message),
            other => bail!("Unexpected service reply: {other:?}"),
        };
    }
    let res = run_elevated_plan_async(ElevatedPlan::PanicReset).await?;
    if !res.ok {
        bail!(res.message);
    }
    res.apply_outcome.context("Missing reset outcome")
}

pub async fn dispatch_clean_nrpt() -> Result<usize> {
    if is_elevated() {
        return clean_flagged_nrpt_rules();
    }
    if is_service_pipe_reachable() {
        return match send_service_command(&ServiceCommand::CleanNrpt).await? {
            ServiceResponse::NrptCleaned { removed } => Ok(removed),
            ServiceResponse::Error { message } => bail!(message),
            _ => Ok(0),
        };
    }
    let res = run_elevated_plan_async(ElevatedPlan::CleanNrpt).await?;
    if !res.ok {
        bail!(res.message);
    }
    Ok(res.nrpt_cleaned.unwrap_or(0))
}

pub async fn dispatch_install_service() -> Result<()> {
    if is_elevated() {
        return install_service();
    }
    let res = run_elevated_plan_async(ElevatedPlan::InstallService).await?;
    if !res.ok {
        bail!(res.message);
    }
    Ok(())
}

pub async fn dispatch_uninstall_service() -> Result<()> {
    if is_elevated() {
        return uninstall_service();
    }
    let res = run_elevated_plan_async(ElevatedPlan::UninstallService).await?;
    if !res.ok {
        bail!(res.message);
    }
    Ok(())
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
    let service_id = backup_id.strip_prefix("service:");
    if service_id.is_none() {
        match store.load_backup(&backup_id) {
            Ok(snapshot) if is_elevated() => {
                let _ = stop_service_proxy_if_running().await;
                return execute_restore_backup_snapshot(&snapshot, restore_nrpt);
            }
            Ok(snapshot) => {
                let plan = ElevatedPlan::RestoreBackup {
                    backup_id,
                    restore_nrpt,
                    snapshot: Some(snapshot),
                };
                let result = run_elevated_plan_async(plan).await?;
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
    validate_browser_policy(&browser_id, &action)?;
    if is_elevated() {
        return apply_browser_policy(&browser_id, &action);
    }
    let res =
        run_elevated_plan_async(ElevatedPlan::SetBrowserPolicy { browser_id, action }).await?;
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
        ElevatedPlan::Apply { request } => {
            if !request.dry_run {
                let _ = stop_service_proxy_if_running().await;
            }
            match execute_apply_request(&store, &request).await {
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
            }
        }
        ElevatedPlan::PanicReset => {
            let _ = stop_service_proxy_if_running().await;
            match execute_panic_reset(&store, false) {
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
            }
        }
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
            let _ = stop_service_proxy_if_running().await;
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
