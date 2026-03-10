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

    // 2. Fetch user rules & rule subscriptions
    let user_rules = crate::commands::rules::get_rules(app.clone())
        .unwrap_or_else(|_| vec![]);
    let rule_subs = crate::commands::rules::get_rule_subscriptions(app.clone())
        .unwrap_or_else(|_| vec![]);

    // 2.5 Ensure Geo Files
    ensure_geo_files(&app_dir).await.map_err(|e| format!("Failed to ensure Geo database files: {}", e))?;

    // 3. Generate config
    let full_config = generate_config(
        &mode, 
        node_config, 
        user_rules, 
        rule_subs,
        dns_config, 
        &port_config,
        &app_dir
    );

    // 4. Write config to config_path
    let config_str = serde_json::to_string_pretty(&full_config)
        .map_err(|e| format!("Failed to serialize config: {}", e))?;
    
    fs::write(&config_path, config_str)
        .map_err(|e| format!("Failed to write config: {}", e))?;

    // 4. Start sing-box
    let config_path_str = config_path.to_str().ok_or("Invalid path string")?;
    manager.start(&app, config_path_str).await?;

    if mode == "system" {
        // Use the http port defined in our config, fallback to 7890
        let http_port = port_config.get("http").and_then(|v| v.as_u64()).unwrap_or(7890) as u16;
        let proxy_address = format!("127.0.0.1:{}", http_port);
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

fn get_state_path(app: &AppHandle) -> std::path::PathBuf {
    app.path().app_data_dir().unwrap_or_default().join("proxy_state.json")
}

#[command]
pub fn save_proxy_state(app: AppHandle, node_id: String, mode: String) -> Result<(), String> {
    let path = get_state_path(&app);
    let state = serde_json::json!({ "active_node_id": node_id, "mode": mode });
    let content = serde_json::to_string(&state).map_err(|e| e.to_string())?;
    fs::write(path, content).map_err(|e| e.to_string())?;
    Ok(())
}

#[command]
pub fn get_proxy_state(app: AppHandle) -> Result<Value, String> {
    let path = get_state_path(&app);
    if !path.exists() {
        return Ok(serde_json::json!({ "active_node_id": "", "mode": "rule" }));
    }
    let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let state = serde_json::from_str(&content).map_err(|e| e.to_string())?;
    Ok(state)
}

async fn ensure_geo_files(app_dir: &std::path::Path) -> Result<(), String> {
    let geoip_path = app_dir.join("geoip.db");
    let geosite_path = app_dir.join("geosite.db");

    let client = reqwest::Client::builder()
        .user_agent("clash-verge/v1.3.8")
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;

    if !geoip_path.exists() {
        log::info!("Downloading geoip.db...");
        let url = "https://github.com/SagerNet/sing-geoip/releases/latest/download/geoip.db";
        let resp = client.get(url).send().await.map_err(|e| format!("Failed to download geoip.db: {}", e))?;
        let bytes = resp.bytes().await.map_err(|e| format!("Failed to get geoip bytes: {}", e))?;
        fs::write(&geoip_path, bytes).map_err(|e| format!("Failed to write geoip.db: {}", e))?;
        log::info!("geoip.db downloaded.");
    }

    if !geosite_path.exists() {
        log::info!("Downloading geosite.db...");
        let url = "https://github.com/SagerNet/sing-geosite/releases/latest/download/geosite.db";
        let resp = client.get(url).send().await.map_err(|e| format!("Failed to download geosite.db: {}", e))?;
        let bytes = resp.bytes().await.map_err(|e| format!("Failed to get geosite bytes: {}", e))?;
        fs::write(&geosite_path, bytes).map_err(|e| format!("Failed to write geosite.db: {}", e))?;
        log::info!("geosite.db downloaded.");
    }

    Ok(())
}

#[command]
pub fn get_app_config() -> Result<Value, String> {
    Ok(serde_json::json!({
        "default_ports": {
            "http": 7890,
            "socks": 7891
        },
        "tun_mtu": 9000
    }))
}
