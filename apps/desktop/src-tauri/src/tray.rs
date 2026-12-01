use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Open DNSPlane", true, None::<&str>)?;
    let check = MenuItem::with_id(app, "check", "Check Resolvers Now", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause5m", "Captive Portal Pause (5m)", true, None::<&str>)?;
    let reset = MenuItem::with_id(app, "panic-reset", "Panic Reset to DHCP", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit DNSPlane", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show, &check, &pause, &reset, &sep, &quit])?;

    let mut builder = TrayIconBuilder::with_id("dnsplane-tray")
        .menu(&menu)
        .tooltip("DNSPlane — Encrypted DNS & Split-DNS");

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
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

fn reveal_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}
