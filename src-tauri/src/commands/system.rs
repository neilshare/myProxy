use tauri::{command, AppHandle, Emitter};
use serde_json::Value;
use std::time::Duration;
use std::sync::atomic::{AtomicBool, Ordering};

static IS_POLLING: AtomicBool = AtomicBool::new(false);

#[command]
pub async fn start_traffic_push(app: AppHandle) -> Result<(), String> {
    if !IS_POLLING.swap(true, Ordering::Relaxed) {
        tauri::async_runtime::spawn(async move {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_millis(500))
                .build()
                .unwrap_or_default();

            let mut consecutive_failures: u32 = 0;

            while IS_POLLING.load(Ordering::Relaxed) {
                let mut up = 0;
                let mut down = 0;
                let mut connections = 0;
                let mut request_ok = false;

                // Fetch traffic
                if let Ok(resp) = client.get("http://127.0.0.1:9090/traffic").send().await {
                    if let Ok(json) = resp.json::<Value>().await {
                        up = json["up"].as_u64().unwrap_or(0);
                        down = json["down"].as_u64().unwrap_or(0);
                        request_ok = true;
                    }
                }

                // Fetch connections
                if let Ok(resp) = client.get("http://127.0.0.1:9090/connections").send().await {
                    if let Ok(json) = resp.json::<Value>().await {
                        if let Some(arr) = json["connections"].as_array() {
                            connections = arr.len();
                        }
                        request_ok = true;
                    }
                }

                let _ = app.emit("traffic-update", serde_json::json!({
                    "up": up,
                    "down": down,
                    "connections": connections
                }));

                // R-3: Error recovery — back off or stop on consecutive failures
                if request_ok {
                    consecutive_failures = 0;
                    tokio::time::sleep(Duration::from_secs(1)).await;
                } else {
                    consecutive_failures += 1;
                    if consecutive_failures >= 15 {
                        // Too many failures, auto-stop
                        IS_POLLING.store(false, Ordering::Relaxed);
                        log::warn!("Traffic push auto-stopped after {} consecutive failures", consecutive_failures);
                        break;
                    } else if consecutive_failures >= 5 {
                        // Back off to 5s interval
                        tokio::time::sleep(Duration::from_secs(5)).await;
                    } else {
                        tokio::time::sleep(Duration::from_secs(1)).await;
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

#[command]
pub async fn get_connections() -> Result<Value, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;

    match client.get("http://127.0.0.1:9090/connections").send().await {
        Ok(resp) => {
            let json = resp.json::<Value>().await.map_err(|e| e.to_string())?;
            if let Some(arr) = json["connections"].as_array() {
                Ok(serde_json::Value::Array(arr.clone()))
            } else {
                Ok(serde_json::json!([]))
            }
        },
        Err(_) => Ok(serde_json::json!([])),
    }
}
