use tauri::{AppHandle, command, Manager};
use serde_json::{json, Value};
use std::fs;

// Secure and stable wrapper for getting user-defined routing rules from disk
#[command]
pub fn get_rules(app: AppHandle) -> Result<Vec<Value>, String> {
    let app_dir = app.path().app_data_dir()
        .map_err(|_| "Failed to get app data dir".to_string())?;

    let rules_path = app_dir.join("rules.json");
    if !rules_path.exists() {
        // Return default rules if none exist
        let default_rules = vec![
            json!({"id": "1", "type": "domain_suffix", "match": "google.com", "policy": "proxy"}),
            json!({"id": "2", "type": "geosite", "match": "cn", "policy": "direct"}),
            json!({"id": "3", "type": "geoip", "match": "cn", "policy": "direct"}),
        ];
        return Ok(default_rules);
    }

    let content = fs::read_to_string(rules_path)
        .map_err(|e| format!("Failed to read rules file: {}", e))?;

    let rules: Vec<Value> = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse rules JSON: {}", e))?;

    Ok(rules)
}

// Persist user-defined routing rules to disk safely
#[command]
pub fn save_rules(app: AppHandle, rules: Vec<Value>) -> Result<(), String> {
    let app_dir = app.path().app_data_dir()
        .map_err(|_| "Failed to get app data dir".to_string())?;

    if !app_dir.exists() {
        fs::create_dir_all(&app_dir)
            .map_err(|e| format!("Failed to create app data dir: {}", e))?;
    }

    let rules_path = app_dir.join("rules.json");
    let content = serde_json::to_string_pretty(&rules)
        .map_err(|e| format!("Failed to serialize rules: {}", e))?;

    fs::write(&rules_path, content)
        .map_err(|e| format!("Failed to write rules file: {}", e))?;

    log::info!("Saved {} routing rules.", rules.len());
    Ok(())
}
