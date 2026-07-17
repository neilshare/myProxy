use serde_json::{json, Value};
use std::collections::HashSet;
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

    crate::core::storage::atomic_write(&rules_path, content.as_bytes(), false)?;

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

    let content = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read rule subscriptions: {}", e))?;

    let mut subs: Vec<Value> = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse rule subscriptions JSON: {}", e))?;

    let original = subs.clone();
    canonicalize_subscriptions(&mut subs)?;
    if subs != original {
        let cache_dir = app_dir.join("rule_cache");
        for (before, after) in original.iter().zip(&subs) {
            let old_tag = before
                .get("tag")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let new_tag = after.get("tag").and_then(Value::as_str).unwrap_or_default();
            let legacy_tag: String = old_tag
                .chars()
                .filter(|character| {
                    character.is_ascii_alphanumeric() || *character == '-' || *character == '_'
                })
                .collect();
            let old_cache = cache_dir.join(format!("{legacy_tag}.srs"));
            let new_cache = cache_dir.join(format!("{new_tag}.srs"));
            if old_cache.exists() && !new_cache.exists() {
                fs::rename(&old_cache, &new_cache).map_err(|error| {
                    format!(
                        "Failed to migrate rule cache {}: {error}",
                        old_cache.display()
                    )
                })?;
            }
        }
        let migrated = serde_json::to_string_pretty(&subs)
            .map_err(|error| format!("Failed to serialize migrated subscriptions: {error}"))?;
        crate::core::storage::atomic_write(&path, migrated.as_bytes(), false)?;
    }

    Ok(subs)
}

fn canonicalize_subscriptions(subscriptions: &mut [Value]) -> Result<(), String> {
    let mut tags = HashSet::new();
    for subscription in subscriptions {
        let original = subscription
            .get("tag")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let canonical = crate::core::rule_tag::canonical_rule_tag(original)?;
        if !tags.insert(canonical.clone()) {
            return Err(format!("Duplicate canonical rule tag: {canonical}"));
        }
        let object = subscription
            .as_object_mut()
            .ok_or_else(|| "Rule subscription must be an object".to_string())?;
        object.insert("tag".to_string(), Value::String(canonical));
    }
    Ok(())
}

#[command]
pub fn save_rule_subscriptions(
    app: AppHandle,
    mut subscriptions: Vec<Value>,
) -> Result<Vec<Value>, String> {
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Failed to get config dir".to_string())?;

    if !app_dir.exists() {
        let _ = fs::create_dir_all(&app_dir);
    }

    canonicalize_subscriptions(&mut subscriptions)?;

    let path = app_dir.join("rule_subscriptions.json");
    let content = serde_json::to_string_pretty(&subscriptions)
        .map_err(|e| format!("Failed to serialize rule subscriptions: {}", e))?;

    crate::core::storage::atomic_write(&path, content.as_bytes(), false)?;

    Ok(subscriptions)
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

    let sanitized_tag = crate::core::rule_tag::canonical_rule_tag(&tag)?;

    let file_name = format!("{}.srs", sanitized_tag);
    let path = cache_dir.join(&file_name);

    log::info!("Refreshing rule set: {}", sanitized_tag);
    let body_bytes = crate::core::http::fetch_limited(&url, 50 * 1024 * 1024).await?;
    let total_bytes = body_bytes.len();

    crate::core::storage::atomic_write(&path, &body_bytes, false)?;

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

    crate::core::http::fetch_limited_text(&url, 1024 * 1024).await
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

    crate::core::storage::atomic_write(&path, content.as_bytes(), false)?;

    log::info!("Saved routing settings: {:?}", settings);
    Ok(())
}
