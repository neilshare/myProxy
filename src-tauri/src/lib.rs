pub mod commands;
pub mod core;
pub mod tray;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_shell::init())
    .manage(commands::subscription::NodeState(tokio::sync::Mutex::new(Vec::new())))
    .manage(core::singbox::SingBoxManager::new())
    .manage(core::state::AppState::new())
    .setup(|app| {
      app.handle().plugin(
        tauri_plugin_log::Builder::default()
          .level(log::LevelFilter::Info)
          .build(),
      )?;

      tray::setup_tray(app)?;

      // Sync tray with saved state
      let handle = app.handle().clone();
      if let Ok(state_val) = commands::proxy::get_proxy_state(handle.clone()) {
          let mode = state_val.get("mode").and_then(|v| v.as_str()).unwrap_or("rule");
          tray::update_tray_menu(&handle, mode, false);
      }

      // R-2: Graceful shutdown — stop traffic push + proxy on window close
      let handle_shutdown = app.handle().clone();
      let window = app.get_webview_window("main").expect("main window");
      window.on_window_event(move |event| {
        if let tauri::WindowEvent::CloseRequested { .. } = event {
          // Stop traffic polling
          commands::system::stop_traffic_push().ok();

          // Async cleanup: stop proxy service
          let h = handle_shutdown.clone();
          tauri::async_runtime::spawn(async move {
            let mgr = h.state::<core::singbox::SingBoxManager>();
            mgr.stop().await.ok();
            core::sysproxy::disable_system_proxy().ok();
          });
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
    ])
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
}
