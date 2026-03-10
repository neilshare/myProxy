use tauri::{AppHandle, Emitter};
use tauri_plugin_shell::process::CommandChild;
use tauri_plugin_shell::ShellExt;
use tokio::sync::Mutex;

pub struct SingBoxManager {
    child: Mutex<Option<CommandChild>>,
    log_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl SingBoxManager {
    pub fn new() -> Self {
        Self {
            child: Mutex::new(None),
            log_task: Mutex::new(None),
        }
    }

    pub async fn start(&self, app: &AppHandle, config_path: &str) -> Result<(), String> {
        let mut child_guard = self.child.lock().await;
        if let Some(child) = child_guard.take() {
            let _ = child.kill();
        }

        let mut log_guard = self.log_task.lock().await;
        if let Some(task) = log_guard.take() {
            task.abort();
        }

        log::info!("Spawning sing-box sidecar with config: {}", config_path);

        let app_clone = app.clone();
        let command = app.shell()
            .sidecar("sing-box")
            .map_err(|e| format!("Failed to create sidecar command: {}", e))?
            .args(["run", "-c", config_path]);

        let (mut rx, child) = command.spawn().map_err(|e| format!("Failed to spawn sing-box: {}", e))?;
        
        // Listen to process output
        let log_handle = tokio::spawn(async move {
            while let Some(event) = rx.recv().await {
                match event {
                    tauri_plugin_shell::process::CommandEvent::Stdout(line) => {
                        let msg = String::from_utf8_lossy(&line);
                        log::info!("[sing-box] {}", msg.trim());
                        let _ = app_clone.emit("singbox-collect-log", serde_json::json!({
                            "time": chrono::Local::now().format("%H:%M:%S").to_string(),
                            "level": "INFO",
                            "message": msg.trim()
                        }));
                    },
                    tauri_plugin_shell::process::CommandEvent::Stderr(line) => {
                        let msg = String::from_utf8_lossy(&line);
                        log::error!("[sing-box] {}", msg.trim());
                        let _ = app_clone.emit("singbox-collect-log", serde_json::json!({
                            "time": chrono::Local::now().format("%H:%M:%S").to_string(),
                            "level": "ERROR",
                            "message": msg.trim()
                        }));
                    },
                    tauri_plugin_shell::process::CommandEvent::Terminated(payload) => {
                        log::warn!("[sing-box] Terminated with status: {:?}", payload.code);
                    },
                    _ => {}
                }
            }
        });

        *log_guard = Some(log_handle);
        *child_guard = Some(child);
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), String> {
        let mut child_guard = self.child.lock().await;
        if let Some(child) = child_guard.take() {
            let _ = child.kill();
        }

        let mut log_guard = self.log_task.lock().await;
        if let Some(task) = log_guard.take() {
            task.abort();
        }

        Ok(())
    }

    pub async fn restart(&self, app: &AppHandle, config_path: &str) -> Result<(), String> {
        self.stop().await?;
        self.start(app, config_path).await
    }
}
