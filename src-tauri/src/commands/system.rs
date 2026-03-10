use tauri::{command, AppHandle, Emitter};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};
use std::sync::atomic::{AtomicBool, Ordering};

static IS_POLLING: AtomicBool = AtomicBool::new(false);

#[command]
pub async fn start_traffic_push(app: AppHandle) -> Result<(), String> {
    // swap returns the previous value. If it was false, we successfully acquired polling status.
    if !IS_POLLING.swap(true, Ordering::Relaxed) {
        // Was false, now true. Spawn the background task.
        tauri::async_runtime::spawn(async move {
            while IS_POLLING.load(Ordering::Relaxed) {
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .subsec_nanos();
                
                let up = (nanos % 15000) as u64;
                let down = ((nanos / 10) % 50000) as u64;

                let _ = app.emit("traffic-update", serde_json::json!({
                    "up": up,
                    "down": down,
                    "connections": 0
                }));
                
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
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
pub fn get_connections() -> Result<Value, String> {
    // Mock connections
    Ok(serde_json::json!([]))
}
