#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod commands;
mod privileged;
mod tray;
mod updater;

use clap::Parser;
use cli::{Cli, run_cli_command};
use commands::AppState;
use dnsplane_core::model::WindowBounds;
use dnsplane_core::store::ConfigStore;
use privileged::run_internal_apply;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, WindowEvent};
use tokio::sync::Mutex;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MonitorRect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

fn bounds_is_on_any_monitor(
    x: i32,
    y: i32,
    width: u32,
    _height: u32,
    monitors: &[MonitorRect],
) -> bool {
    if x < -10_000 || y < -10_000 {
        return false;
    }
    let w = i64::from(width.max(1));
    let right = i64::from(x) + w;
    monitors.iter().any(|m| {
        if m.width <= 0 || m.height <= 0 {
            return false;
        }
        let m_right = i64::from(m.x) + i64::from(m.width);
        let horiz_overlap = right.min(m_right) - i64::from(x).max(i64::from(m.x));
        let titlebar_visible = y >= m.y - 16 && y <= m.y + m.height - 48;
        horiz_overlap >= 80 && titlebar_visible
    })
}

fn restore_main_window_bounds(win: &tauri::WebviewWindow, bounds: &WindowBounds) {
    if bounds.width >= 900 && bounds.height >= 600 {
        let _ = win.set_size(PhysicalSize::new(bounds.width, bounds.height));
    }
    let monitors: Vec<MonitorRect> = win
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let pos = m.position();
            let size = m.size();
            MonitorRect {
                x: pos.x,
                y: pos.y,
                width: size.width as i32,
                height: size.height as i32,
            }
        })
        .collect();

    if let (Some(x), Some(y)) = (bounds.x, bounds.y)
        && bounds_is_on_any_monitor(x, y, bounds.width, bounds.height, &monitors)
    {
        let _ = win.set_position(PhysicalPosition::new(x, y));
    } else {
        let _ = win.center();
    }

    if bounds.maximized {
        let _ = win.maximize();
    }
}

pub fn save_main_window_bounds(app: &tauri::AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    if win.is_minimized().unwrap_or(false) {
        return;
    }
    let maximized = win.is_maximized().unwrap_or(false);
    let Ok(size) = win.outer_size() else {
        return;
    };
    let Ok(pos) = win.outer_position() else {
        return;
    };
    if pos.x < -10_000 || pos.y < -10_000 || size.width < 400 || size.height < 300 {
        return;
    }

    let state = app.state::<AppState>();
    let mut settings = state.store.load_settings();
    if let Some(prev) = settings.window_bounds.as_ref()
        && maximized
    {
        // Preserve previous unmaximized size/position when closing from a maximized state.
        settings.window_bounds = Some(WindowBounds {
            width: prev.width,
            height: prev.height,
            x: prev.x,
            y: prev.y,
            maximized: true,
        });
    } else {
        settings.window_bounds = Some(WindowBounds {
            width: size.width,
            height: size.height,
            x: Some(pos.x),
            y: Some(pos.y),
            maximized,
        });
    }
    let _ = state.store.save_settings(&settings);
}

fn should_hide_to_tray(close_to_tray: bool, tray_present: bool) -> bool {
    close_to_tray && tray_present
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

    let store = ConfigStore::new(ConfigStore::default_app_dir()).unwrap_or_else(|_| {
        ConfigStore::new(std::env::temp_dir().join("DNSPlane")).expect("temp store")
    });
    let initial_settings = store.load_settings();
    let initial_bounds = initial_settings.window_bounds.clone();
    let initial_close_to_tray = initial_settings.close_to_tray;
    let initial_language = initial_settings.language;

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::reveal_main_window(app);
        }))
        .on_menu_event(tray::handle_menu_event)
        .manage(AppState {
            store,
            captive_pause: Arc::new(Mutex::new(None)),
            captive_op_lock: Mutex::new(()),
            save_rules_lock: Mutex::new(()),
            staged_update: Arc::new(Mutex::new(None)),
            tray_visible: Arc::new(AtomicBool::new(false)),
        })
        .setup(move |app| {
            tray::cleanup_stale_dnsplane_tray_entries();
            if let Some(win) = app.get_webview_window("main")
                && let Some(ref bounds) = initial_bounds
            {
                restore_main_window_bounds(&win, bounds);
            }
            if initial_close_to_tray {
                match tray::sync_tray(app.handle(), true, initial_language) {
                    Ok(visible) => {
                        app.state::<AppState>()
                            .tray_visible
                            .store(visible, Ordering::SeqCst);
                    }
                    Err(err) => {
                        tracing::warn!("failed to create system tray icon: {err}");
                    }
                }
            }

            // Start zero-CPU push Windows network interface watcher with Lagged recovery + 500ms debounce
            let handle = app.handle().clone();
            if let Ok(watcher) = dnsplane_win::start_network_watcher() {
                let mut rx = watcher.subscribe();
                tauri::async_runtime::spawn(async move {
                    use tokio::sync::broadcast::error::RecvError;
                    let _keep_alive = watcher;
                    while let Ok(_) | Err(RecvError::Lagged(_)) = rx.recv().await {
                        let deadline =
                            tokio::time::Instant::now() + std::time::Duration::from_millis(500);
                        loop {
                            match tokio::time::timeout_at(deadline, rx.recv()).await {
                                Ok(Ok(_)) | Ok(Err(RecvError::Lagged(_))) => continue,
                                Ok(Err(RecvError::Closed)) => return,
                                Err(_) => break,
                            }
                        }
                        let _ = handle.emit("network-changed", ());
                    }
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                save_main_window_bounds(app);
                let state = app.state::<AppState>();
                let settings = state.store.load_settings();
                let tray_present = state.tray_visible.load(Ordering::SeqCst)
                    && app.tray_by_id(tray::TRAY_ID).is_some();
                if should_hide_to_tray(settings.close_to_tray, tray_present) {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    tray::remove_tray(app);
                    app.exit(0);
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
            commands::check_app_update,
            commands::download_app_update,
            commands::install_downloaded_update,
            commands::open_release_url,
            commands::start_window_drag,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DNSPlane");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_window_bounds_against_available_monitors() {
        let monitors = vec![
            MonitorRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            MonitorRect {
                x: 1920,
                y: 0,
                width: 1920,
                height: 1080,
            },
        ];

        assert!(bounds_is_on_any_monitor(120, 80, 1220, 780, &monitors));
        assert!(bounds_is_on_any_monitor(2100, 100, 1220, 780, &monitors));
        // Reject Windows minimized sentinel (-32000, -32000) and disconnected monitor bounds
        assert!(!bounds_is_on_any_monitor(
            -32_000, -32_000, 1220, 780, &monitors
        ));
        assert!(!bounds_is_on_any_monitor(4200, 100, 1220, 780, &monitors));
        assert!(!bounds_is_on_any_monitor(100, 1060, 1220, 780, &monitors));
    }

    #[test]
    fn closes_process_unless_both_close_to_tray_and_tray_present() {
        assert!(should_hide_to_tray(true, true));
        assert!(!should_hide_to_tray(true, false));
        assert!(!should_hide_to_tray(false, true));
        assert!(!should_hide_to_tray(false, false));
    }
}
