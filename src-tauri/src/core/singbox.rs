use tauri::AppHandle;
use tauri_plugin_shell::process::CommandChild;
use tauri_plugin_shell::ShellExt;
use tokio::sync::Mutex;

pub struct SingBoxManager {
    child: Mutex<Option<CommandChild>>,
}

impl SingBoxManager {
    pub fn new() -> Self {
        Self {
            child: Mutex::new(None),
        }
    }

    pub async fn start(&self, app: &AppHandle, config_path: &str) -> Result<(), String> {
        let mut child_guard = self.child.lock().await;
        if let Some(child) = child_guard.take() {
            let _ = child.kill(); // Stop existing before starting
        }

        // Using Tauri sidecar
        // Make sure to match the externalBin key in tauri.conf.json: "bin/sing-box"
        let command = app.shell()
            .sidecar("sing-box")
            .map_err(|e| format!("Failed to create sidecar command: {}", e))?
            .args(["run", "-c", config_path]);

        let (_rx, child) = command.spawn().map_err(|e| format!("Failed to spawn sing-box: {}", e))?;
        
        *child_guard = Some(child);
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), String> {
        let mut child_guard = self.child.lock().await;
        if let Some(child) = child_guard.take() {
            let _ = child.kill();
        }
        Ok(())
    }

    pub async fn restart(&self, app: &AppHandle, config_path: &str) -> Result<(), String> {
        self.stop().await?;
        self.start(app, config_path).await
    }
}
