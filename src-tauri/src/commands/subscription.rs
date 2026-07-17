use crate::core::subscription::fetch_subscription;
use serde_json::Value;
use std::fs;
use tauri::command;
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

// A simple in-memory store for nodes. In a real app this would be saved to disk.
pub struct NodeState(pub Mutex<Vec<Value>>);

fn get_nodes_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|p| p.join("nodes.json"))
        .map_err(|_| "Failed to get config dir".to_string())
}

fn save_nodes_to_disk(app: &AppHandle, nodes: &Vec<Value>) -> Result<(), String> {
    let path = get_nodes_path(app)?;
    let app_dir = app
        .path()
        .app_config_dir()
        .map_err(|_| "Config dir fail".to_string())?;
    if !app_dir.exists() {
        let _ = fs::create_dir_all(&app_dir);
    }
    let content = serde_json::to_string_pretty(nodes).map_err(|e| e.to_string())?;
    crate::core::storage::atomic_write(&path, content.as_bytes(), true)?;
    Ok(())
}

fn is_importable_node(node: &Value) -> bool {
    let node_type = node
        .get("config")
        .and_then(|config| config.get("type"))
        .and_then(|value| value.as_str())
        .or_else(|| node.get("type").and_then(|value| value.as_str()))
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    !matches!(
        node_type.as_str(),
        "selector"
            | "urltest"
            | "fallback"
            | "load-balance"
            | "relay"
            | "direct"
            | "block"
            | "reject"
    )
}

#[command]
pub async fn add_subscription(
    app: AppHandle,
    url: String,
    state: tauri::State<'_, NodeState>,
) -> Result<Vec<Value>, String> {
    let url_trim = url.trim();
    let content = if url_trim.starts_with("http://") || url_trim.starts_with("https://") {
        log::info!("Fetching remote subscription");
        fetch_subscription(&url).await?
    } else {
        url.clone()
    };

    let nodes: Vec<Value> = crate::core::subscription::parse_subscription(&content)
        .into_iter()
        .filter(is_importable_node)
        .collect();

    if nodes.is_empty() {
        return Err("No valid nodes found in the provided link/content".to_string());
    }

    // Save to state
    let mut guarded_nodes = state.0.lock().await;
    guarded_nodes.extend(nodes.clone());

    // Persist
    save_nodes_to_disk(&app, &guarded_nodes)?;

    Ok(nodes)
}

#[command]
pub async fn get_nodes(
    app: AppHandle,
    state: tauri::State<'_, NodeState>,
) -> Result<Vec<Value>, String> {
    let mut nodes = state.0.lock().await;

    if nodes.is_empty() {
        if let Ok(path) = get_nodes_path(&app) {
            if path.exists() {
                if let Ok(content) = fs::read_to_string(path) {
                    if let Ok(p_nodes) = serde_json::from_str::<Vec<Value>>(&content) {
                        let sanitized_nodes: Vec<Value> =
                            p_nodes.into_iter().filter(is_importable_node).collect();
                        *nodes = sanitized_nodes;
                        let _ = save_nodes_to_disk(&app, &nodes);
                    }
                }
            }
        }
    }

    Ok(nodes.clone())
}

#[command]
pub async fn delete_node(
    app: AppHandle,
    id: String,
    state: tauri::State<'_, NodeState>,
) -> Result<(), String> {
    let mut nodes = state.0.lock().await;
    nodes.retain(|n| n["id"].as_str() != Some(&id));
    save_nodes_to_disk(&app, &nodes)?;
    Ok(())
}
