use tauri::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem},
    tray::{TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, Wry,
};

pub fn setup_tray(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle();

    // Initial tray setup with English or detected system language
    let lang = "en-US"; // Default, will be updated by frontend during sync
    let tray_menu = create_tray_menu(handle, "off", false, lang)?;

    let _tray = TrayIconBuilder::<Wry>::with_id("main-tray")
        .menu(&tray_menu)
        .icon(app.default_window_icon().unwrap().clone())
        .on_menu_event(
            |handle: &AppHandle<Wry>, event: MenuEvent| match event.id.as_ref() {
                "quit" => {
                    let h = handle.clone();
                    // S-1: Proactive cleanup before process termination
                    tauri::async_runtime::block_on(async move {
                        if let (Some(manager), Some(state)) = (
                            h.try_state::<crate::core::singbox::SingBoxManager>(),
                            h.try_state::<crate::core::state::AppState>(),
                        ) {
                            let _operation = state.operation.lock().await;
                            match crate::core::cleanup_proxy_runtime(&h, &manager, &state).await {
                                Ok(()) => crate::core::singbox::SingBoxManager::remove_pid_file(&h),
                                Err(error) => {
                                    log::error!("Tray shutdown cleanup failed: {}", error)
                                }
                            }
                        }
                    });
                    handle.exit(0);
                }
                "show" => {
                    if let Some(window) = handle.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
                "mode_off" => {
                    let _ = handle.emit("tray-mode-switch", "off");
                }
                "mode_system" => {
                    let _ = handle.emit("tray-mode-switch", "system");
                }
                "mode_tun" => {
                    let _ = handle.emit("tray-mode-switch", "tun");
                }
                _ => {}
            },
        )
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

/// Create the tray menu with proper checkmarks and language
fn create_tray_menu(
    handle: &AppHandle<Wry>,
    mode: &str,
    connected: bool,
    lang: &str,
) -> tauri::Result<Menu<Wry>> {
    let is_zh = lang.starts_with("zh");

    let t_show = if is_zh {
        "显示主界面"
    } else {
        "Open myProxy"
    };
    let t_status_connected = if is_zh {
        "状态: 已连接"
    } else {
        "Status: Connected"
    };
    let t_status_disconnected = if is_zh {
        "状态: 未连接"
    } else {
        "Status: Disconnected"
    };
    let t_mode_direct = if is_zh {
        "模式: 直连"
    } else {
        "Mode: Direct (Off)"
    };
    let t_mode_system = if is_zh {
        "模式: 系统代理"
    } else {
        "Mode: System Proxy"
    };
    let t_mode_tun = if is_zh {
        "模式: TUN 模式"
    } else {
        "Mode: TUN"
    };
    let t_quit = if is_zh { "退出" } else { "Quit" };

    let show_i = MenuItem::with_id(handle, "show", t_show, true, None::<&str>)?;
    let status_text = if connected {
        format!("{} ({})", t_status_connected, mode.to_uppercase())
    } else {
        t_status_disconnected.to_string()
    };
    let status_i = MenuItem::with_id(handle, "status", &status_text, false, None::<&str>)?;

    let sep1 = tauri::menu::PredefinedMenuItem::separator(handle)?;

    let mode_off = CheckMenuItem::with_id(
        handle,
        "mode_off",
        t_mode_direct,
        true,
        mode == "off" || mode == "rule",
        None::<&str>,
    )?;
    let mode_system = CheckMenuItem::with_id(
        handle,
        "mode_system",
        t_mode_system,
        true,
        mode == "system",
        None::<&str>,
    )?;
    let mode_tun = CheckMenuItem::with_id(
        handle,
        "mode_tun",
        t_mode_tun,
        true,
        mode == "tun",
        None::<&str>,
    )?;

    let sep2 = tauri::menu::PredefinedMenuItem::separator(handle)?;
    let quit_i = MenuItem::with_id(handle, "quit", t_quit, true, None::<&str>)?;

    Menu::with_items(
        handle,
        &[
            &show_i,
            &status_i,
            &sep1,
            &mode_off,
            &mode_system,
            &mode_tun,
            &sep2,
            &quit_i,
        ],
    )
}

/// Sync the tray menu items with the current application state and language
pub fn update_tray_menu(handle: &AppHandle<Wry>, mode: &str, connected: bool, lang: &str) {
    if let Some(tray) = handle.tray_by_id("main-tray") {
        match create_tray_menu(handle, mode, connected, lang) {
            Ok(menu) => {
                let _ = tray.set_menu(Some(menu));
            }
            Err(e) => {
                log::error!("Failed to create tray menu: {}", e);
            }
        }
    }
}
