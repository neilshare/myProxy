use crate::core::singbox::SingBoxManager;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{command, AppHandle, Emitter, Manager};

static IS_POLLING: AtomicBool = AtomicBool::new(false);

fn traffic_response_is_retryable_failure(status: reqwest::StatusCode) -> bool {
    !status.is_success()
}

/// H-2: Traffic push now uses authenticated Clash API requests
#[command]
pub async fn start_traffic_push(app: AppHandle) -> Result<(), String> {
    if !IS_POLLING.swap(true, Ordering::Relaxed) {
        tauri::async_runtime::spawn(async move {
            let client = reqwest::Client::new();
            let conn_client = reqwest::Client::builder()
                .timeout(Duration::from_millis(500))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new());
            let mut consecutive_failures: u32 = 0;

            while IS_POLLING.load(Ordering::Relaxed) {
                let manager = app.state::<SingBoxManager>();
                let auth_header = format!("Bearer {}", manager.get_clash_secret().await);
                // Fetch traffic — Clash API /traffic is a streaming SSE endpoint
                match client
                    .get("http://127.0.0.1:9090/traffic")
                    .header("Authorization", &auth_header)
                    .send()
                    .await
                {
                    Ok(mut resp) => {
                        if traffic_response_is_retryable_failure(resp.status()) {
                            consecutive_failures += 1;
                            log::warn!(
                                "Traffic push HTTP status {}; failure {}/15",
                                resp.status(),
                                consecutive_failures
                            );
                            if consecutive_failures >= 20 {
                                log::warn!(
                                    "Traffic push encountering many failures, slowing down..."
                                );
                                tokio::time::sleep(Duration::from_secs(5)).await;
                                consecutive_failures = 0;
                            } else {
                                tokio::time::sleep(Duration::from_secs(1)).await;
                            }
                            continue;
                        }

                        consecutive_failures = 0;
                        while IS_POLLING.load(Ordering::Relaxed) {
                            match resp.chunk().await {
                                Ok(Some(chunk)) => {
                                    if let Ok(text) = String::from_utf8(chunk.to_vec()) {
                                        for line in text.lines().filter(|l| !l.is_empty()) {
                                            if let Ok(json) = serde_json::from_str::<Value>(line) {
                                                let up = json["up"].as_u64().unwrap_or(0);
                                                let down = json["down"].as_u64().unwrap_or(0);

                                                // Fetch connections quickly
                                                let mut connections = 0;
                                                if let Ok(c_resp) = conn_client
                                                    .get("http://127.0.0.1:9090/connections")
                                                    .header("Authorization", &auth_header)
                                                    .send()
                                                    .await
                                                {
                                                    if c_resp.status().is_success() {
                                                        if let Ok(c_json) =
                                                            c_resp.json::<Value>().await
                                                        {
                                                            if let Some(arr) =
                                                                c_json["connections"].as_array()
                                                            {
                                                                connections = arr.len();
                                                            }
                                                        }
                                                    }
                                                }

                                                let _ = app.emit(
                                                    "traffic-update",
                                                    serde_json::json!({
                                                        "up": up,
                                                        "down": down,
                                                        "connections": connections
                                                    }),
                                                );
                                            }
                                        }
                                    }
                                }
                                Ok(None) => break, // stream closed
                                Err(_) => break,   // error reading chunk
                            }
                        }
                    }
                    Err(_) => {
                        consecutive_failures += 1;
                        if consecutive_failures >= 20 {
                            log::warn!(
                                "Traffic push encountered {} consecutive connection errors, slowing down...",
                                consecutive_failures
                            );
                            tokio::time::sleep(Duration::from_secs(5)).await;
                            consecutive_failures = 0;
                        } else {
                            tokio::time::sleep(Duration::from_secs(1)).await;
                        }
                    }
                }
            }
        });
    }
    Ok(())
}

#[command]
pub fn stop_traffic_push() -> Result<(), String> {
    IS_POLLING.store(false, Ordering::Relaxed);
    Ok(())
}

#[command]
pub fn set_auto_start(enable: bool) -> Result<(), String> {
    if enable {
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(path_str) = exe_path.to_str() {
                crate::core::sysproxy::enable_auto_start(path_str)
                    .map_err(|e| format!("Failed to enable auto-start: {:?}", e))?;
            }
        }
    } else {
        crate::core::sysproxy::disable_auto_start()
            .map_err(|e| format!("Failed to disable auto-start: {:?}", e))?;
    }
    Ok(())
}

/// H-2: Connections endpoint now uses authenticated Clash API requests
#[command]
pub async fn get_connections(app: AppHandle) -> Result<Value, String> {
    let manager = app.state::<SingBoxManager>();
    let auth_header = format!("Bearer {}", manager.get_clash_secret().await);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;

    match client
        .get("http://127.0.0.1:9090/connections")
        .header("Authorization", &auth_header)
        .send()
        .await
    {
        Ok(resp) => {
            let json = resp.json::<Value>().await.map_err(|e| e.to_string())?;
            Ok(json)
        }
        Err(e) => {
            log::error!("Failed to fetch connections: {}", e);
            Ok(serde_json::json!({ "connections": [] }))
        }
    }
}
#[command]
pub async fn update_tray_language(app: AppHandle, lang: String) -> Result<(), String> {
    use tauri::Manager;
    let state = app.state::<crate::core::state::AppState>();

    // Update local state
    {
        let mut lang_guard = state.language.lock().await;
        *lang_guard = lang.clone();
    }

    // Update tray menu
    let lifecycle = state.lifecycle.lock().await;
    let mode = lifecycle.mode().unwrap_or("off");
    let connected = lifecycle.is_running();

    crate::tray::update_tray_menu(&app, mode, connected, &lang);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_polling_counts_non_success_http_status_as_failure() {
        assert!(!traffic_response_is_retryable_failure(
            reqwest::StatusCode::OK
        ));
        assert!(traffic_response_is_retryable_failure(
            reqwest::StatusCode::UNAUTHORIZED
        ));
        assert!(traffic_response_is_retryable_failure(
            reqwest::StatusCode::NOT_FOUND
        ));
        assert!(traffic_response_is_retryable_failure(
            reqwest::StatusCode::INTERNAL_SERVER_ERROR
        ));
    }
}
