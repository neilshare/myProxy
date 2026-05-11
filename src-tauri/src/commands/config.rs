use crate::core::singbox::SingBoxManager;
use serde_json::Value;
use std::fs;
use tauri::{command, AppHandle, Manager, State};

#[command]
pub fn get_config(app: AppHandle) -> Result<Value, String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Failed to get config dir".to_string())?;

    let config_path = app_dir.join("config.json");
    if !config_path.exists() {
        return Ok(serde_json::json!({}));
    }

    let config_str = fs::read_to_string(config_path)
        .map_err(|e| format!("Failed to read config file: {}", e))?;

    let config_json: Value = serde_json::from_str(&config_str)
        .map_err(|e| format!("Failed to parse config json: {}", e))?;

    Ok(config_json)
}

#[command]
pub async fn save_config(
    app: AppHandle,
    config: Value,
    manager: State<'_, SingBoxManager>,
) -> Result<(), String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Failed to get config dir".to_string())?;

    if !app_dir.exists() {
        fs::create_dir_all(&app_dir)
            .map_err(|e| format!("Failed to create executable dir: {}", e))?;
    }

    let config_path = app_dir.join("config.json");
    let config_str = serde_json::to_string_pretty(&config)
        .map_err(|e| format!("Failed to serialize config: {}", e))?;

    fs::write(&config_path, config_str).map_err(|e| format!("Failed to write config: {}", e))?;

    // Get current mode
    let mut current_mode = String::from("rule");
    let state_path = app_dir.join("proxy_state.json");
    if let Ok(content) = fs::read_to_string(&state_path) {
        if let Ok(state) = serde_json::from_str::<Value>(&content) {
            current_mode = state["mode"].as_str().unwrap_or("rule").to_string();
        }
    }

    // Restart proxy with new config
    let config_path_str = config_path.to_str().ok_or("Invalid path string")?;
    manager
        .restart(&app, config_path_str, &current_mode)
        .await?;

    log::info!("Saved and restarted sing-box with edited config.");
    Ok(())
}
