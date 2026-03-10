use tauri::command;
use serde_json::Value;
use crate::core::subscription::fetch_subscription;
use tokio::sync::Mutex;

// A simple in-memory store for nodes. In a real app this would be saved to disk.
pub struct NodeState(pub Mutex<Vec<Value>>);

#[command]
pub async fn add_subscription(url: String, state: tauri::State<'_, NodeState>) -> Result<Vec<Value>, String> {
    log::info!("Fetching subscription from: {}", url);
    let content = fetch_subscription(&url).await?;
    let nodes = crate::core::subscription::parse_subscription(&content);
    
    // Save to state
    let mut guarded_nodes = state.0.lock().await;
    guarded_nodes.extend(nodes.clone());
    
    Ok(nodes)
}

#[command]
pub async fn get_nodes(state: tauri::State<'_, NodeState>) -> Result<Vec<Value>, String> {
    let nodes = state.0.lock().await;
    Ok(nodes.clone())
}
