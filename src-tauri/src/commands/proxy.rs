use tauri::{AppHandle, command, State, Manager};
use serde_json::Value;
use std::fs;
use crate::core::singbox::SingBoxManager;
use crate::core::config_gen::generate_config;

#[command]
pub async fn start_proxy(
    app: AppHandle, 
    mode: String,
    node_config: Value, 
    dns_config: Value,
    port_config: Value,
    manager: State<'_, SingBoxManager>
) -> Result<(), String> {
    // 1. Resolve path to store config.json
    let app_dir = app.path().app_data_dir()
        .map_err(|_| "Failed to get app data dir".to_string())?;
    
    if !app_dir.exists() {
        fs::create_dir_all(&app_dir).map_err(|e| format!("Failed to create App Data dir: {}", e))?;
    }

    let config_path = app_dir.join("config.json");

    // 2. Fetch user rules
    let user_rules = crate::commands::rules::get_rules(app.clone())
        .unwrap_or_else(|_| vec![]);

    // 3. Generate config
    let full_config = generate_config(&mode, node_config, user_rules, dns_config, &port_config);

    // 4. Write config to config_path
    let config_str = serde_json::to_string_pretty(&full_config)
        .map_err(|e| format!("Failed to serialize config: {}", e))?;
    
    fs::write(&config_path, config_str)
        .map_err(|e| format!("Failed to write config: {}", e))?;

    // 4. Start sing-box
    let config_path_str = config_path.to_str().ok_or("Invalid path string")?;
    manager.start(&app, config_path_str).await?;

    if mode == "system" {
        // By default use the mixed port defined in our config, fallback to 2081
        let mixed_port = port_config.get("mixed").and_then(|v| v.as_u64()).unwrap_or(2081) as u16;
        let proxy_address = format!("127.0.0.1:{}", mixed_port);
        let _ = crate::core::sysproxy::enable_system_proxy(&proxy_address, "localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*");
    } else {
        let _ = crate::core::sysproxy::disable_system_proxy();
    }

    log::info!("Started sing-box with config at {}", config_path_str);
    Ok(())
}

#[command]
pub async fn stop_proxy(manager: State<'_, SingBoxManager>) -> Result<(), String> {
    manager.stop().await?;
    let _ = crate::core::sysproxy::disable_system_proxy();
    log::info!("Stopped sing-box");
    Ok(())
}

#[command]
pub fn switch_mode(mode: String) -> Result<(), String> {
    // "system" or "tun" or "off"
    log::info!("Switching mode to {}", mode);
    Ok(())
}

#[command]
pub async fn test_node_latency(node_id: String, server: String, port: u16) -> Result<u16, String> {
    log::info!("Testing latency for Node {} at {}:{}", node_id, server, port);
    // Simple TCP connect test
    let addr = format!("{}:{}", server, port);
    let start = std::time::Instant::now();
    
    // We add a total timeout of 3 seconds for the test
    match tokio::time::timeout(std::time::Duration::from_secs(3), tokio::net::TcpStream::connect(&addr)).await {
        Ok(Ok(_stream)) => {
            let elapsed = start.elapsed().as_millis();
            Ok(elapsed as u16)
        },
        Ok(Err(e)) => {
            Err(format!("Connection rejected: {}", e))
        },
        Err(_) => {
            Err("Connection timed out".to_string())
        }
    }
}
