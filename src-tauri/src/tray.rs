use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, Emitter
};
use crate::core::singbox::SingBoxManager;

pub fn setup_tray(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let show_i = MenuItem::with_id(app, "show", "Open myProxy", true, None::<&str>)?;
    
    let mode_off = MenuItem::with_id(app, "mode_off", "Mode: Direct (Off)", true, None::<&str>)?;
    let mode_system = MenuItem::with_id(app, "mode_system", "Mode: System Proxy", true, None::<&str>)?;
    let mode_tun = MenuItem::with_id(app, "mode_tun", "Mode: TUN", true, None::<&str>)?;
    
    let menu = Menu::with_items(app, &[&show_i, &mode_off, &mode_system, &mode_tun, &quit_i])?;

    TrayIconBuilder::new()
        .menu(&menu)
        // using the default app icon here
        .icon(app.default_window_icon().unwrap().clone())
        .on_menu_event(|app: &AppHandle, event| match event.id.as_ref() {
            "quit" => {
                // Graceful shutdown sequence
                if let Some(manager) = app.try_state::<SingBoxManager>() {
                    let _ = manager.stop();
                }
                let _ = crate::core::sysproxy::disable_system_proxy();
                app.cleanup_before_exit();
                app.exit(0);
            }
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "mode_off" => { let _ = app.emit("tray-mode-switch", "off"); }
            "mode_system" => { let _ = app.emit("tray-mode-switch", "system"); }
            "mode_tun" => { let _ = app.emit("tray-mode-switch", "tun"); }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let tauri::tray::TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .build(app)?;

    Ok(())
}
