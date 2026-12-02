use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub const TRAY_ID: &str = "dnsplane-tray";

fn load_tray_icon(app: &AppHandle) -> Option<tauri::image::Image<'static>> {
    if let Some(icon) = app.default_window_icon() {
        return Some(icon.clone().to_owned());
    }
    tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png")).ok()
}

pub fn remove_tray(app: &AppHandle) {
    let _ = app.remove_tray_by_id(TRAY_ID);
}

pub fn sync_tray(app: &AppHandle, enabled: bool) -> tauri::Result<bool> {
    if enabled {
        setup_tray(app)?;
        Ok(app.tray_by_id(TRAY_ID).is_some())
    } else {
        remove_tray(app);
        Ok(false)
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    if app.tray_by_id(TRAY_ID).is_some() {
        return Ok(());
    }

    let show = MenuItem::with_id(app, "show", "Open DNSPlane", true, None::<&str>)?;
    let check = MenuItem::with_id(app, "check", "Check Resolvers Now", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause5m", "Captive Portal Pause (5m)", true, None::<&str>)?;
    let reset = MenuItem::with_id(app, "panic-reset", "Panic Reset to DHCP", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit DNSPlane", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show, &check, &pause, &reset, &sep, &quit])?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("DNSPlane — Encrypted DNS & Split-DNS")
        .show_menu_on_left_click(false);

    if let Some(icon) = load_tray_icon(app) {
        builder = builder.icon(icon);
    }

    builder
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => reveal_main_window(app),
            "check" => {
                reveal_main_window(app);
                let _ = app.emit("tray-action", "check");
            }
            "pause5m" => {
                reveal_main_window(app);
                let _ = app.emit("tray-action", "pause5m");
            }
            "panic-reset" => {
                reveal_main_window(app);
                let _ = app.emit("tray-action", "panic-reset");
            }
            "quit" => {
                crate::save_main_window_bounds(app);
                remove_tray(app);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                reveal_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

pub fn reveal_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        #[cfg(windows)]
        force_windows_foreground(&win);
    }
}

#[cfg(windows)]
fn force_windows_foreground(win: &tauri::WebviewWindow) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
    };

    let Ok(raw_hwnd) = win.hwnd() else {
        return;
    };
    let target_hwnd: HWND = raw_hwnd.0.cast();
    if target_hwnd.is_null() {
        return;
    }

    unsafe {
        let fg_hwnd = GetForegroundWindow();
        if fg_hwnd == target_hwnd {
            return;
        }
        let current_tid = GetCurrentThreadId();
        let fg_tid = if fg_hwnd.is_null() {
            0
        } else {
            GetWindowThreadProcessId(fg_hwnd, std::ptr::null_mut())
        };
        let attached = current_tid != 0 && fg_tid != 0 && current_tid != fg_tid
            && AttachThreadInput(current_tid, fg_tid, 1) != 0;
        let _ = SetForegroundWindow(target_hwnd);
        if attached {
            let _ = AttachThreadInput(current_tid, fg_tid, 0);
        }
    }
}
