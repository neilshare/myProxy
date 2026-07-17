pub mod commands;
pub mod core;
pub mod tray;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    std::panic::set_hook(Box::new(|info| {
        log::error!("CRITICAL PANIC OCCURRED: {:?}", info);
        // Never mutate system proxy without an ownership snapshot. A persisted
        // snapshot is recovered during the next application startup.
    }));

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(commands::subscription::NodeState(tokio::sync::Mutex::new(
            Vec::new(),
        )))
        .manage(core::singbox::SingBoxManager::new())
        .manage(core::state::AppState::new())
        .setup(|app| {
            log::info!("[PERF] Setup start");
            app.handle().plugin(
                tauri_plugin_log::Builder::default()
                    .level(log::LevelFilter::Info)
                    .build(),
            )?;

            tray::setup_tray(app)?;
            log::info!("[PERF] Tray setup complete");
            core::singbox::SingBoxManager::cleanup_stale_pid_file(app.handle());
            log::info!("[PERF] PID cleanup complete");
            match core::sysproxy::recover_persisted_proxy_state(app.handle()) {
                Ok(true) => log::warn!("Recovered system proxy state from an interrupted session"),
                Ok(false) => {}
                Err(error) => {
                    log::error!("System proxy crash recovery failed: {error}");
                    let snapshot = core::sysproxy::load_persisted_proxy_state(app.handle())
                        .ok()
                        .flatten();
                    let state = app.state::<core::state::AppState>();
                    tauri::async_runtime::block_on(async move {
                        let mut session = state.system_proxy.lock().await;
                        session.snapshot = snapshot;
                        // Blocks start from overwriting the durable recovery record.
                        session.mutated = true;
                    });
                }
            }

            // Sync tray with saved state
            let handle = app.handle().clone();
            log::info!("[PERF] Fetching proxy state for tray...");
            if let Ok(state_val) = commands::proxy::get_proxy_state(handle.clone()) {
                let mode = state_val
                    .get("mode")
                    .and_then(|v| v.as_str())
                    .unwrap_or("rule");
                tray::update_tray_menu(&handle, mode, false, "en-US");
                log::info!("[PERF] Initial tray menu updated with mode: {}", mode);
            }

            // R-2: 'Hide on Close' — prevent app termination on window close, keep proxy running
            let window = app
                .get_webview_window("main")
                .ok_or_else(|| std::io::Error::other("main window is unavailable"))?;
            let window_clone = window.clone();
            window.on_window_event(move |event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    // Hide to tray instead of closing
                    api.prevent_close();
                    let _ = window_clone.hide();
                    log::info!("Main window hidden to tray");
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::proxy::start_proxy,
            commands::proxy::stop_proxy,
            commands::proxy::restart_proxy,
            commands::proxy::update_proxy_settings,
            commands::proxy::test_node_latency,
            commands::proxy::save_proxy_state,
            commands::proxy::get_proxy_state,
            commands::proxy::get_app_config,
            commands::proxy::check_proxy_health,
            commands::config::get_config,
            commands::config::save_config,
            commands::subscription::add_subscription,
            commands::subscription::get_nodes,
            commands::subscription::delete_node,
            commands::system::start_traffic_push,
            commands::system::stop_traffic_push,
            commands::system::get_connections,
            commands::system::set_auto_start,
            commands::rules::get_rules,
            commands::rules::save_rules,
            commands::rules::get_rule_subscriptions,
            commands::rules::save_rule_subscriptions,
            commands::rules::refresh_rule_subscription,
            commands::rules::get_rule_set_content,
            commands::rules::get_routing_settings,
            commands::rules::save_routing_settings,
            commands::system::update_tray_language,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = event {
                log::info!("Application exiting — performing final cleanup...");

                // 1. Stop traffic pushing
                commands::system::stop_traffic_push().ok();

                // 2. Stop sing-box and restore the user's previous system proxy
                let h = app_handle.clone();
                tauri::async_runtime::block_on(async move {
                    if let (Some(manager), Some(state)) = (
                        h.try_state::<core::singbox::SingBoxManager>(),
                        h.try_state::<core::state::AppState>(),
                    ) {
                        let _operation = state.operation.lock().await;
                        match core::cleanup_proxy_runtime(&h, &manager, &state).await {
                            Ok(()) => core::singbox::SingBoxManager::remove_pid_file(&h),
                            Err(error) => log::error!("Final proxy cleanup failed: {}", error),
                        }
                    }
                });

                log::info!("Cleanup finished.");
            }
        });
}
