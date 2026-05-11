use serde_json::{json, Value};
use std::fs;
use tauri::{command, AppHandle, Manager};

// Secure and stable wrapper for getting user-defined routing rules from disk
#[command]
pub fn get_rules(app: AppHandle) -> Result<Vec<Value>, String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Failed to get config dir".to_string())?;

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

    let content =
        fs::read_to_string(rules_path).map_err(|e| format!("Failed to read rules file: {}", e))?;

    let rules: Vec<Value> =
        serde_json::from_str(&content).map_err(|e| format!("Failed to parse rules JSON: {}", e))?;

    Ok(rules)
}

// Persist user-defined routing rules to disk safely
#[command]
pub fn save_rules(app: AppHandle, rules: Vec<Value>) -> Result<(), String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Failed to get config dir".to_string())?;

    if !app_dir.exists() {
        fs::create_dir_all(&app_dir)
            .map_err(|e| format!("Failed to create executable dir: {}", e))?;
    }

    let rules_path = app_dir.join("rules.json");
    let content = serde_json::to_string_pretty(&rules)
        .map_err(|e| format!("Failed to serialize rules: {}", e))?;

    fs::write(&rules_path, content).map_err(|e| format!("Failed to write rules file: {}", e))?;

    log::info!("Saved {} routing rules.", rules.len());
    Ok(())
}
#[command]
pub fn get_rule_subscriptions(app: AppHandle) -> Result<Vec<Value>, String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Failed to get config dir".to_string())?;

    let path = app_dir.join("rule_subscriptions.json");
    if !path.exists() {
        let defaults = vec![
            json!({
                "id": "def-geoip-cn",
                "tag": "geoip-cn",
                "url": "https://cdn.jsdelivr.net/gh/DustinWin/ruleset_geodata@sing-box/geoip-cn.srs",
                "policy": "direct",
                "enabled": true,
                "download_detour": "direct"
            }),
            json!({
                "id": "def-geosite-cn",
                "tag": "geosite-cn",
                "url": "https://cdn.jsdelivr.net/gh/DustinWin/ruleset_geodata@sing-box/geosite-cn.srs",
                "policy": "direct",
                "enabled": true,
                "download_detour": "direct"
            }),
            json!({
                "id": "def-reject",
                "tag": "reject",
                "url": "https://cdn.jsdelivr.net/gh/Loyalsoldier/sing-box-rules@release/reject.srs",
                "policy": "reject",
                "enabled": true,
                "download_detour": "direct"
            }),
        ];
        return Ok(defaults);
    }

    let content = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read rule subscriptions: {}", e))?;

    let subs: Vec<Value> = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse rule subscriptions JSON: {}", e))?;

    Ok(subs)
}

#[command]
pub fn save_rule_subscriptions(app: AppHandle, subscriptions: Vec<Value>) -> Result<(), String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Failed to get config dir".to_string())?;

    if !app_dir.exists() {
        let _ = fs::create_dir_all(&app_dir);
    }

    let path = app_dir.join("rule_subscriptions.json");
    let content = serde_json::to_string_pretty(&subscriptions)
        .map_err(|e| format!("Failed to serialize rule subscriptions: {}", e))?;

    fs::write(&path, content)
        .map_err(|e| format!("Failed to write rule subscriptions file: {}", e))?;

    Ok(())
}
/// M-2: Rule subscription download with status check, size limit, and atomic write
#[command]
pub async fn refresh_rule_subscription(
    app: AppHandle,
    tag: String,
    url: String,
) -> Result<(), String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Failed to get config dir".to_string())?;

    let cache_dir = app_dir.join("rule_cache");
    if !cache_dir.exists() {
        let _ = fs::create_dir_all(&cache_dir);
    }

    let sanitized_tag = tag
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .collect::<String>();

    if sanitized_tag.is_empty() {
        return Err("Invalid tag name".to_string());
    }

    let file_name = format!("{}.srs", sanitized_tag);
    let path = cache_dir.join(&file_name);
    let tmp_path = cache_dir.join(format!("{}.tmp", sanitized_tag));

    log::info!("Refreshing rule set: {} from {}", sanitized_tag, url);

    let client = reqwest::Client::builder()
        .user_agent("clash-verge/v1.3.8")
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Network error: {}", e))?;

    // M-2: Check HTTP status
    if !resp.status().is_success() {
        return Err(format!("规则下载失败: HTTP {}", resp.status()));
    }

    // M-2: Check Content-Length (50MB limit for rule sets)
    const MAX_RULE_SIZE: u64 = 50 * 1024 * 1024;
    if let Some(len) = resp.content_length() {
        if len > MAX_RULE_SIZE {
            return Err(format!(
                "规则文件过大 ({:.1}MB)，上限为50MB",
                len as f64 / 1024.0 / 1024.0
            ));
        }
    }

    // M-2: Stream download with byte limit (handles missing Content-Length)
    let mut total_bytes: u64 = 0;
    let mut body_bytes = Vec::new();
    let mut stream = resp.bytes_stream();
    use futures_util::StreamExt;
    while let Some(chunk_result) = stream.next().await {
        let chunk = chunk_result.map_err(|e| format!("下载中断: {}", e))?;
        total_bytes += chunk.len() as u64;
        if total_bytes > MAX_RULE_SIZE {
            return Err("规则文件超过50MB限制，已中止下载".to_string());
        }
        body_bytes.extend_from_slice(&chunk);
    }

    // M-2: Atomic write — write to temp file first, then rename
    fs::write(&tmp_path, &body_bytes).map_err(|e| format!("Failed to write temp cache: {}", e))?;
    fs::rename(&tmp_path, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path); // cleanup temp on rename failure
        format!("Failed to finalize cache file: {}", e)
    })?;

    log::info!(
        "Rule set {} refreshed successfully ({} bytes)",
        sanitized_tag,
        total_bytes
    );
    Ok(())
}

#[command]
pub async fn get_rule_set_content(url: String) -> Result<String, String> {
    // M-2: Check file type before making the request to avoid wasted bandwidth
    if url.ends_with(".srs") {
        return Ok("Binary SRS file content (Preview not available for binary format)".to_string());
    }

    let client = reqwest::Client::builder()
        .user_agent("clash-verge/v1.3.8")
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Fetch failed: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| format!("Decode failed: {}", e))?;
    Ok(text)
}

#[command]
pub fn get_routing_settings(app: AppHandle) -> Result<Value, String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Failed to get config dir".to_string())?;

    let path = app_dir.join("routing_settings.json");
    if !path.exists() {
        let defaults = json!({
            "bypass_cn": true,
            "bypass_lan": true,
            "china_dns": true
        });
        return Ok(defaults);
    }

    let content =
        fs::read_to_string(path).map_err(|e| format!("Failed to read routing settings: {}", e))?;

    let settings: Value = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse routing settings: {}", e))?;

    Ok(settings)
}

#[command]
pub fn save_routing_settings(app: AppHandle, settings: Value) -> Result<(), String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Failed to get config dir".to_string())?;

    if !app_dir.exists() {
        let _ = fs::create_dir_all(&app_dir);
    }

    let path = app_dir.join("routing_settings.json");
    let content = serde_json::to_string_pretty(&settings)
        .map_err(|e| format!("Failed to serialize routing settings: {}", e))?;

    fs::write(&path, content)
        .map_err(|e| format!("Failed to write routing settings file: {}", e))?;

    log::info!("Saved routing settings: {:?}", settings);
    Ok(())
}
