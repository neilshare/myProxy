use tauri::{
    menu::{Menu, MenuItem, CheckMenuItem, MenuEvent},
    tray::{TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Emitter, Wry
};
use crate::core::singbox::SingBoxManager;

pub fn setup_tray(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle();
    let tray_menu = create_tray_menu(handle, "off", false)?;
    
    let _tray = TrayIconBuilder::<Wry>::with_id("main-tray")
        .menu(&tray_menu)
        .icon(app.default_window_icon().unwrap().clone())
        .on_menu_event(|handle: &AppHandle<Wry>, event: MenuEvent| match event.id.as_ref() {
            "quit" => {
                let h = handle.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(manager) = h.try_state::<SingBoxManager>() {
                        let _ = manager.stop().await;
                    }
                    let _ = crate::core::sysproxy::disable_system_proxy();
                    h.cleanup_before_exit();
                    h.exit(0);
                });
            }
            "show" => {
                if let Some(window) = handle.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "mode_off" => { let _ = handle.emit("tray-mode-switch", "off"); }
            "mode_system" => { let _ = handle.emit("tray-mode-switch", "system"); }
            "mode_tun" => { let _ = handle.emit("tray-mode-switch", "tun"); }
            _ => {}
        })
        .on_tray_icon_event(|tray, event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: tauri::tray::MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Up,
                ..
            } = event
            {
                let handle = tray.app_handle();
                if let Some(window) = handle.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .build(handle)?;

    Ok(())
}

/// Create the tray menu with proper checkmarks
fn create_tray_menu(handle: &AppHandle<Wry>, mode: &str, connected: bool) -> tauri::Result<Menu<Wry>> {
    let show_i = MenuItem::with_id(handle, "show", "Open myProxy", true, None::<&str>)?;
    let status_text = if connected { format!("Status: Connected ({})", mode.to_uppercase()) } else { "Status: Disconnected".to_string() };
    let status_i = MenuItem::with_id(handle, "status", &status_text, false, None::<&str>)?;
    
    let sep1 = tauri::menu::PredefinedMenuItem::separator(handle)?;
    
    let mode_off = CheckMenuItem::with_id(handle, "mode_off", "Mode: Direct (Off)", true, mode == "off" || mode == "rule", None::<&str>)?;
    let mode_system = CheckMenuItem::with_id(handle, "mode_system", "Mode: System Proxy", true, mode == "system", None::<&str>)?;
    let mode_tun = CheckMenuItem::with_id(handle, "mode_tun", "Mode: TUN", true, mode == "tun", None::<&str>)?;
    
    let sep2 = tauri::menu::PredefinedMenuItem::separator(handle)?;
    let quit_i = MenuItem::with_id(handle, "quit", "Quit", true, None::<&str>)?;
    
    Menu::with_items(handle, &[&show_i, &status_i, &sep1, &mode_off, &mode_system, &mode_tun, &sep2, &quit_i])
}

/// Sync the tray menu items with the current application state
pub fn update_tray_menu(handle: &AppHandle<Wry>, mode: &str, connected: bool) {
    if let Some(tray) = handle.tray_by_id("main-tray") {
        match create_tray_menu(handle, mode, connected) {
            Ok(menu) => {
                let _ = tray.set_menu(Some(menu));
            }
            Err(e) => {
                log::error!("Failed to create tray menu: {}", e);
            }
        }
    }
}
