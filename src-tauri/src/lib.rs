pub mod commands;
pub mod core;
pub mod tray;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
  tauri::Builder::default()
    .plugin(tauri_plugin_shell::init())
    .manage(commands::subscription::NodeState(tokio::sync::Mutex::new(Vec::new())))
    .manage(core::singbox::SingBoxManager::new())
    .setup(|app| {
      if cfg!(debug_assertions) {
        app.handle().plugin(
          tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build(),
        )?;
      }
      tray::setup_tray(app)?;
      Ok(())
    })
    .invoke_handler(tauri::generate_handler![
        commands::proxy::start_proxy,
        commands::proxy::stop_proxy,
        commands::proxy::switch_mode,
        commands::proxy::test_node_latency,
        commands::proxy::save_proxy_state,
        commands::proxy::get_proxy_state,
        commands::proxy::get_app_config,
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
