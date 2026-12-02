use dnsplane_core::model::Language;
use std::path::Path;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub const TRAY_ID: &str = "dnsplane-tray";

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn normalize_win_path_for_cmp(raw: &str) -> String {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix(r"\\?\")
        .or_else(|| trimmed.strip_prefix("//?/"))
        .unwrap_or(trimmed);
    stripped.replace('/', "\\").to_ascii_lowercase()
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn is_stale_dnsplane_notify_entry(exe_path: &str, tooltip: &str, current_exe: &Path) -> bool {
    if !tooltip.trim().starts_with("DNSPlane") {
        return false;
    }
    let normalized_exe = normalize_win_path_for_cmp(exe_path);
    let file_name = normalized_exe.rsplit('\\').next().unwrap_or("");
    if file_name != "dnsplane.exe" {
        return false;
    }
    normalized_exe != normalize_win_path_for_cmp(&current_exe.to_string_lossy())
}

/// Removes stale duplicate `DNSPlane` entries from Windows `NotifyIconSettings` left behind
/// when portable ZIP archives were previously launched from different folders.
pub fn cleanup_stale_dnsplane_tray_entries() {
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};

        let Ok(current_exe) = std::env::current_exe() else {
            return;
        };
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let Ok(root) =
            hkcu.open_subkey_with_flags(r"Control Panel\NotifyIconSettings", KEY_READ | KEY_WRITE)
        else {
            return;
        };

        let stale_keys: Vec<String> = root
            .enum_keys()
            .flatten()
            .filter(|sub_name| {
                let Ok(sub) = root.open_subkey_with_flags(sub_name, KEY_READ) else {
                    return false;
                };
                let exe: String = sub.get_value("ExecutablePath").unwrap_or_default();
                let tip: String = sub.get_value("InitialTooltip").unwrap_or_default();
                is_stale_dnsplane_notify_entry(&exe, &tip, &current_exe)
            })
            .collect();

        for key_name in stale_keys {
            let _ = root.delete_subkey_all(&key_name);
        }
    }
}

fn load_tray_icon(app: &AppHandle) -> Option<tauri::image::Image<'static>> {
    if let Ok(img) = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png")) {
        return Some(img);
    }
    if let Some(icon) = app.default_window_icon() {
        return Some(icon.clone().to_owned());
    }
    tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png")).ok()
}

fn build_tray_menu(app: &AppHandle, lang: Language) -> tauri::Result<Menu<tauri::Wry>> {
    let (show_lbl, check_lbl, pause_lbl, reset_lbl, quit_lbl) = match lang {
        Language::Ru => (
            "Открыть DNSPlane",
            "Проверить резолверы",
            "Пауза Captive Portal (5 мин)",
            "Аварийный сброс на DHCP",
            "Выйти из DNSPlane",
        ),
        Language::En => (
            "Open DNSPlane",
            "Check Resolvers Now",
            "Captive Portal Pause (5m)",
            "Panic Reset to DHCP",
            "Quit DNSPlane",
        ),
    };

    let show = MenuItem::with_id(app, "show", show_lbl, true, None::<&str>)?;
    let check = MenuItem::with_id(app, "check", check_lbl, true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause5m", pause_lbl, true, None::<&str>)?;
    let reset = MenuItem::with_id(app, "panic-reset", reset_lbl, true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", quit_lbl, true, None::<&str>)?;

    Menu::with_items(app, &[&show, &check, &pause, &reset, &sep, &quit])
}

/// Global menu event handler registered once on `tauri::Builder`.
pub fn handle_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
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
    }
}

pub fn remove_tray(app: &AppHandle) {
    let _ = app.remove_tray_by_id(TRAY_ID);
}

/// Must be invoked from the main GUI thread (`.setup(...)` or via `app.run_on_main_thread`).
pub fn sync_tray(app: &AppHandle, enabled: bool, lang: Language) -> tauri::Result<bool> {
    if enabled {
        setup_tray(app, lang)?;
        Ok(app.tray_by_id(TRAY_ID).is_some())
    } else {
        if let Some(existing) = app.tray_by_id(TRAY_ID) {
            let _ = existing.set_visible(false);
        }
        Ok(false)
    }
}

pub fn setup_tray(app: &AppHandle, lang: Language) -> tauri::Result<()> {
    cleanup_stale_dnsplane_tray_entries();
    let menu = build_tray_menu(app, lang)?;

    if let Some(existing) = app.tray_by_id(TRAY_ID) {
        let _ = existing.set_menu(Some(menu));
        if let Some(icon) = load_tray_icon(app) {
            let _ = existing.set_icon(Some(icon));
        }
        existing.set_visible(true)?;
        return Ok(());
    }

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .tooltip("DNSPlane — Encrypted DNS & Split-DNS")
        .show_menu_on_left_click(false);

    if let Some(icon) = load_tray_icon(app) {
        builder = builder.icon(icon);
    }

    builder
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => {
                reveal_main_window(tray.app_handle());
            }
            _ => {}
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
        let attached = current_tid != 0
            && fg_tid != 0
            && current_tid != fg_tid
            && AttachThreadInput(current_tid, fg_tid, 1) != 0;
        let _ = SetForegroundWindow(target_hwnd);
        if attached {
            let _ = AttachThreadInput(current_tid, fg_tid, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_only_stale_dnsplane_notify_entries() {
        let current = Path::new(r"F:\Downloads\dnsplane-v1.1.3-windows-x64\dnsplane.exe");
        let tip = "DNSPlane — Encrypted DNS & Split-DNS";

        // Active binary (exact, case-insensitive, or verbatim prefix) must NOT be deleted
        assert!(!is_stale_dnsplane_notify_entry(
            r"F:\Downloads\dnsplane-v1.1.3-windows-x64\dnsplane.exe",
            tip,
            current
        ));
        assert!(!is_stale_dnsplane_notify_entry(
            r"\\?\f:\downloads\dnsplane-v1.1.3-windows-x64\dnsplane.exe",
            tip,
            current
        ));

        // Older unpacked DNSPlane folders -> stale duplicates
        assert!(is_stale_dnsplane_notify_entry(
            r"F:\Downloads\dnsplane-v1.0.1-windows-x64\dnsplane.exe",
            tip,
            current
        ));
        assert!(is_stale_dnsplane_notify_entry(
            r"C:\Users\Demo\Downloads\dnsplane-v1.1.0-windows-x64\dnsplane.exe",
            "DNSPlane",
            current
        ));

        // Unrelated apps or mismatched tooltips -> untouched
        assert!(!is_stale_dnsplane_notify_entry(
            r"C:\Tools\tinyboost\tinyboost.exe",
            tip,
            current
        ));
        assert!(!is_stale_dnsplane_notify_entry(
            r"F:\Downloads\other\dnsplane.exe",
            "Other Utility",
            current
        ));
    }
}
