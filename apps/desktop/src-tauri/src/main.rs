#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod commands;
mod tray;

use clap::Parser;
use cli::{Cli, run_cli_command, run_internal_apply};
use commands::AppState;
use dnsplane_core::store::ConfigStore;
use tokio::sync::Mutex;
use std::sync::Arc;
use tauri::{Emitter, Manager, WindowEvent};

fn attach_parent_console_if_needed() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
        };
        let stdout = GetStdHandle(STD_OUTPUT_HANDLE);
        // Only attach parent console when stdout is not already redirected to a pipe/file.
        if stdout.is_null() || stdout == INVALID_HANDLE_VALUE {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        attach_parent_console_if_needed();
        let parsed = Cli::parse();

        if parsed.service {
            let _ = dnsplane_win::run_windows_service();
            return;
        }

        if let (Some(plan), Some(result)) = (parsed.internal_apply, parsed.result) {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            if let Err(e) = rt.block_on(run_internal_apply(plan, result)) {
                eprintln!("[dnsplane internal-apply error] {e}");
                std::process::exit(1);
            }
            return;
        }

        if let Some(cmd) = parsed.command {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            if let Err(e) = rt.block_on(run_cli_command(cmd)) {
                eprintln!("[dnsplane error] {e}");
                std::process::exit(1);
            }
            return;
        }
    }

    let store = ConfigStore::new(ConfigStore::default_app_dir())
        .unwrap_or_else(|_| ConfigStore::new(std::env::temp_dir().join("DNSPlane")).expect("temp store"));

    tauri::Builder::default()
        .manage(AppState {
            store,
            captive_pause: Arc::new(Mutex::new(None)),
            save_rules_lock: Mutex::new(()),
        })
        .setup(|app| {
            let _ = tray::setup_tray(app.handle());

            // Start zero-CPU push Windows network interface watcher
            let handle = app.handle().clone();
            if let Ok(watcher) = dnsplane_win::start_network_watcher() {
                let mut rx = watcher.subscribe();
                tauri::async_runtime::spawn(async move {
                    let _keep_alive = watcher;
                    while rx.recv().await.is_ok() {
                        let _ = handle.emit("network-changed", ());
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.app_handle().state::<AppState>();
                if state.store.load_settings().close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_full_status,
            commands::get_catalog,
            commands::sync_catalog,
            commands::save_settings,
            commands::add_personal_resolver,
            commands::delete_custom_resolver,
            commands::get_split_rules,
            commands::save_split_rules,
            commands::run_availability_check,
            commands::run_e2e_probe,
            commands::run_browser_audit,
            commands::set_browser_dns_policy,
            commands::run_captive_portal_check,
            commands::apply_resolver,
            commands::panic_reset,
            commands::pause_for_captive_portal,
            commands::resume_from_captive_pause,
            commands::start_split_dns_proxy,
            commands::stop_split_dns_proxy,
            commands::get_query_log,
            commands::set_query_log_paused,
            commands::clear_query_log,
            commands::clean_nrpt,
            commands::list_backups,
            commands::restore_backup,
            commands::install_background_service,
            commands::uninstall_background_service,
            commands::export_user_config,
            commands::import_user_config,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DNSPlane");
}
