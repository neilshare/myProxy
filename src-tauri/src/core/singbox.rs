use std::io::SeekFrom;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_shell::process::CommandChild;
use tauri_plugin_shell::ShellExt;
use tokio::sync::Mutex;
use serde_json::json;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

// Windows: wrapper for process handle to cross thread boundaries
#[cfg(target_os = "windows")]
#[derive(Clone, Copy)]
pub struct SendHandle(pub windows_sys::Win32::Foundation::HANDLE);

#[cfg(target_os = "windows")]
unsafe impl Send for SendHandle {}
#[cfg(target_os = "windows")]
unsafe impl Sync for SendHandle {}

pub struct SingBoxManager {
    child: Mutex<Option<CommandChild>>,
    log_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// TUN mode elevated process PID (cross-platform)
    elevated_pid: Mutex<Option<u32>>,
    /// Windows-only: elevated process handle for lifecycle management
    #[cfg(target_os = "windows")]
    elevated_process: Mutex<Option<SendHandle>>,
}

impl SingBoxManager {
    pub fn new() -> Self {
        Self {
            child: Mutex::new(None),
            log_task: Mutex::new(None),
            elevated_pid: Mutex::new(None),
            #[cfg(target_os = "windows")]
            elevated_process: Mutex::new(None),
        }
    }

    /// Resolve the sing-box sidecar binary path (platform-aware)
    fn resolve_singbox_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
        let base_name = "bin/sing-box";
        let arch = std::env::consts::ARCH;

        #[cfg(target_os = "windows")]
        {
            // 1. Try with full target triple (dev mode)
            let triple = format!("{}-pc-windows-msvc", arch);
            if let Ok(p) = app.path().resolve(
                format!("{}-{}", base_name, triple),
                tauri::path::BaseDirectory::Resource,
            ) {
                let mut p = p;
                p.set_extension("exe");
                if p.exists() {
                    return Ok(p);
                }
            }

            // 2. Try with just arch
            if let Ok(p) = app.path().resolve(
                format!("{}-{}", base_name, arch),
                tauri::path::BaseDirectory::Resource,
            ) {
                let mut p = p;
                p.set_extension("exe");
                if p.exists() {
                    return Ok(p);
                }
            }

            // 3. Try with plain name (bundled prod mode)
            if let Ok(p) = app
                .path()
                .resolve(base_name, tauri::path::BaseDirectory::Resource)
            {
                let mut p = p;
                p.set_extension("exe");
                if p.exists() {
                    return Ok(p);
                }
            }

            // 4. Try in same directory as executable
            if let Ok(exe_p) = std::env::current_exe() {
                if let Some(parent) = exe_p.parent() {
                    let p = parent.join("sing-box.exe");
                    if p.exists() {
                        return Ok(p);
                    }
                    let p = parent.join("bin").join("sing-box.exe");
                    if p.exists() {
                        return Ok(p);
                    }
                }
            }

            log::warn!("Could not find sing-box binary in resources, falling back to PATH");
            Ok(std::path::PathBuf::from("sing-box.exe"))
        }

        #[cfg(target_os = "macos")]
        {
            // 1. Try with full target triple (dev mode on Apple Silicon)
            let triple = format!("{}-apple-darwin", arch);
            if let Ok(p) = app.path().resolve(
                format!("{}-{}", base_name, triple),
                tauri::path::BaseDirectory::Resource,
            ) {
                if p.exists() {
                    return Ok(p);
                }
            }

            // 2. Try with just arch
            if let Ok(p) = app.path().resolve(
                format!("{}-{}", base_name, arch),
                tauri::path::BaseDirectory::Resource,
            ) {
                if p.exists() {
                    return Ok(p);
                }
            }

            // 3. Try with plain name (bundled prod mode)
            if let Ok(p) = app
                .path()
                .resolve(base_name, tauri::path::BaseDirectory::Resource)
            {
                if p.exists() {
                    return Ok(p);
                }
            }

            // 4. Try in the app bundle's MacOS directory
            if let Ok(exe_p) = std::env::current_exe() {
                if let Some(parent) = exe_p.parent() {
                    let p = parent.join("sing-box");
                    if p.exists() {
                        return Ok(p);
                    }
                }
            }

            log::warn!("Could not find sing-box binary in resources, falling back to PATH");
            Ok(std::path::PathBuf::from("sing-box"))
        }

        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            Ok(std::path::PathBuf::from("sing-box"))
        }
    }

    pub async fn start(
        &self,
        app: &AppHandle,
        config_path: &str,
        mode: &str,
    ) -> Result<(), String> {
        // 0. Ensure no older instances are running (cleanup zombies)
        let _ = self.stop().await;
        // Small delay to release port handles
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        // 1. Verify config file exists and is valid JSON
        let config_content =
            std::fs::read_to_string(config_path).map_err(|e| format!("无法读取配置文件: {}", e))?;
        serde_json::from_str::<serde_json::Value>(&config_content)
            .map_err(|e| format!("配置文件无效: {}", e))?;

        let mut child_guard = self.child.lock().await;
        if let Some(child) = child_guard.take() {
            let _ = child.kill();
        }

        let mut log_guard = self.log_task.lock().await;
        if let Some(task) = log_guard.take() {
            task.abort();
        }

        let app_clone = app.clone();
        let log_path = app.path().app_config_dir().unwrap().join("box.log");

        let log_append = |msg: &str| {
            let timestamp = chrono::Local::now()
                .format("%Y-%m-%d %H:%M:%S")
                .to_string();
            let log_entry = format!("[{}] [INFO] [System] {}\n", timestamp, msg);
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log_path)
                .and_then(|mut f| {
                    use std::io::Write;
                    f.write_all(log_entry.as_bytes())
                });
        };

        let _ = std::fs::write(&log_path, b""); // clear previous log file
        // Ensure to remove root-owned files from previous TUN session to avoid Permission Denied
        let app_config_dir = app.path().app_config_dir().unwrap();
        let _ = std::fs::remove_file(app_config_dir.join("engine.log"));
        let _ = std::fs::remove_file(app_config_dir.join("cache.db"));
        
        log_append("Starting sing-box engine...");

        // ── TUN mode: requires elevated privileges ──
        if mode == "tun" {
            #[cfg(target_os = "windows")]
            {
                if !crate::core::tun::check_admin() {
                    let err_msg = "TUN模式需要管理员权限，请以管理员身份运行程序。";
                    log_append(err_msg);
                    return Err(err_msg.to_string());
                }

                log::info!("Spawning sing-box with ELEVATED privileges for TUN mode");

                let singbox_path = Self::resolve_singbox_path(app)?;
                log::info!("Resolved sing-box path: {:?}", singbox_path);

                // Use ShellExecuteExW to get a process handle
                use windows_sys::Win32::UI::Shell::{
                    ShellExecuteExW, SHELLEXECUTEINFOW, SEE_MASK_NOCLOSEPROCESS,
                };
                use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

                let (h_process, pid) = {
                    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
                    let file: Vec<u16> = singbox_path
                        .to_string_lossy()
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .collect();
                    let params: Vec<u16> = format!("run -c \"{}\"\0", config_path)
                        .encode_utf16()
                        .collect();

                    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
                    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
                    info.fMask = SEE_MASK_NOCLOSEPROCESS;
                    info.lpVerb = verb.as_ptr();
                    info.lpFile = file.as_ptr();
                    info.lpParameters = params.as_ptr();
                    info.nShow = SW_HIDE;

                    unsafe {
                        if ShellExecuteExW(&mut info) != 0 {
                            log::info!(
                                "Elevated sing-box started, hProcess: {:?}",
                                info.hProcess
                            );
                            let pid = windows_sys::Win32::System::Threading::GetProcessId(
                                info.hProcess,
                            );
                            (Some(SendHandle(info.hProcess)), Some(pid))
                        } else {
                            (None, None)
                        }
                    }
                };

                if let (Some(h), Some(p)) = (h_process, pid) {
                    let mut process_guard = self.elevated_process.lock().await;
                    *process_guard = Some(h);
                    let mut pid_guard = self.elevated_pid.lock().await;
                    *pid_guard = Some(p);
                    log_append(&format!(
                        "Elevated process started successfully. PID: {}",
                        p
                    ));
                } else {
                    return Err("Failed to start elevated process".to_string());
                }
            }

            #[cfg(target_os = "macos")]
            {
                if !crate::core::tun::check_admin() {
                    log_append("TUN模式需要root权限，正在请求授权...");
                    log::info!("Requesting root for TUN mode via osascript");

                    let singbox_path = Self::resolve_singbox_path(app)?;
                    let script = format!(
                        r#"do shell script "'{}' run -c '{}'" with administrator privileges"#,
                        singbox_path.display(),
                        config_path
                    );

                    match std::process::Command::new("osascript")
                        .arg("-e")
                        .arg(&script)
                        .spawn()
                    {
                        Ok(child) => {
                            let pid = child.id();
                            let mut pid_guard = self.elevated_pid.lock().await;
                            *pid_guard = Some(pid);
                            log_append(&format!(
                                "sing-box TUN 模式已通过 osascript 提权启动, PID: {}",
                                pid
                            ));
                        }
                        Err(e) => {
                            let err_msg = format!("提权启动失败: {}", e);
                            log_append(&err_msg);
                            return Err(err_msg);
                        }
                    }
                } else {
                    // Already root — launch directly via sidecar
                    log::info!("Already root, spawning sing-box sidecar directly for TUN");
                    let command = app
                        .shell()
                        .sidecar("sing-box")
                        .map_err(|e| format!("Failed to create sidecar command: {}", e))?
                        .args(["run", "-c", config_path]);
                    let (_rx, child) = command.spawn().map_err(|e| {
                        let err_msg = format!("Failed to spawn sing-box: {}", e);
                        log::error!("{}", err_msg);
                        log_append(&err_msg);
                        err_msg
                    })?;
                    *child_guard = Some(child);
                    log_append("Sidecar process spawned as root.");
                }
            }

            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            {
                // Linux/other: use pkexec or require root
                if !crate::core::tun::check_admin() {
                    return Err("TUN mode requires root privileges.".to_string());
                }
                let command = app
                    .shell()
                    .sidecar("sing-box")
                    .map_err(|e| format!("Failed to create sidecar command: {}", e))?
                    .args(["run", "-c", config_path]);
                let (_rx, child) = command.spawn().map_err(|e| {
                    let err_msg = format!("Failed to spawn sing-box: {}", e);
                    log::error!("{}", err_msg);
                    log_append(&err_msg);
                    err_msg
                })?;
                *child_guard = Some(child);
            }
        } else {
            // ── System proxy / normal mode — no elevation needed ──
            log::info!("Spawning sing-box sidecar process");
            log_append("Spawning sidecar process...");
            let command = app
                .shell()
                .sidecar("sing-box")
                .map_err(|e| format!("Failed to create sidecar command: {}", e))?
                .args(["run", "-c", config_path]);

            let (_rx, child) = command.spawn().map_err(|e| {
                let err_msg = format!("Failed to spawn sing-box sidecar: {}", e);
                log::error!("{}", err_msg);
                log_append(&err_msg);
                err_msg
            })?;
            *child_guard = Some(child);
            log_append("Sidecar process spawned successfully.");
        }

        // ── Log tailing + health monitoring task ──
        let mode_str = mode.to_string();

        // For system mode, wait a bit for the process to start listening
        if mode_str == "system" {
            log::info!("等待sing-box进程启动并监听端口...");
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }

        let engine_log_path = app.path().app_config_dir().unwrap().join("engine.log");
        let engine_log_path_clone = engine_log_path.clone();

        let log_handle = tokio::spawn(async move {
            let engine_log_path = engine_log_path_clone;

            // Wait for engine log file to be created
            let mut found = false;
            for _ in 0..50 {
                if engine_log_path.exists() {
                    found = true;
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }

            if !found {
                log::error!(
                    "Engine log file was not created within timeout: {:?}",
                    engine_log_path
                );
                let _ = app_clone.emit("singbox-error", "启动超时：日志文件未生成");
                return;
            }

            let mut pos = 0u64;
            let mut last_health_check = std::time::Instant::now();

            loop {
                // Open with sharing permissions on Windows to avoid locking
                let file_result = {
                    #[cfg(target_os = "windows")]
                    {
                        use std::os::windows::fs::OpenOptionsExt;
                        const FILE_SHARE_READ: u32 = 0x00000001;
                        const FILE_SHARE_WRITE: u32 = 0x00000002;
                        const FILE_SHARE_DELETE: u32 = 0x00000004;

                        std::fs::OpenOptions::new()
                            .read(true)
                            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
                            .open(&engine_log_path)
                    }
                    #[cfg(not(target_os = "windows"))]
                    {
                        // POSIX systems allow concurrent reads by default
                        std::fs::File::open(&engine_log_path)
                    }
                };

                if let Ok(file) = file_result {
                    let mut file = tokio::fs::File::from_std(file);
                    let mut buf = vec![0u8; 8192];

                    loop {
                        if let Ok(meta) = file.metadata().await {
                            if meta.len() < pos {
                                pos = 0; // File truncated/rotated
                            }
                        }

                        if file.seek(SeekFrom::Start(pos)).await.is_ok() {
                            match file.read(&mut buf).await {
                                Ok(n) if n > 0 => {
                                    let content = String::from_utf8_lossy(&buf[..n]);
                                    let mut logs = Vec::new();
                                    for line in content.lines() {
                                        let line = line.trim();
                                        if !line.is_empty() {
                                            logs.push(serde_json::json!({
                                                "time": chrono::Local::now().format("%H:%M:%S").to_string(),
                                                "level": "INFO",
                                                "message": line
                                            }));
                                        }
                                    }
                                    if !logs.is_empty() {
                                        let _ = app_clone.emit("singbox-collect-log", logs);
                                    }
                                    pos += n as u64;
                                    // Throttle for UI — prevents freezing when sing-box outputs many lines rapidly
                                    tokio::time::sleep(std::time::Duration::from_millis(100))
                                        .await;
                                }
                                _ => {
                                    // ── Periodic health check every 15 seconds ──
                                    if last_health_check.elapsed().as_secs() > 15 {
                                        #[cfg(target_os = "windows")]
                                        {
                                            let out = std::process::Command::new("tasklist")
                                                .args(["/NH"])
                                                .creation_flags(CREATE_NO_WINDOW)
                                                .output();
                                            if let Ok(out) = out {
                                                let list =
                                                    String::from_utf8_lossy(&out.stdout);
                                                if !list.contains("sing-box") {
                                                    log::error!("sing-box process not found in tasklist (mode={})", mode_str);
                                                    let _ = app_clone.emit(
                                                        "singbox-error",
                                                        "代理核心进程已意外退出。",
                                                    );
                                                    return;
                                                }
                                            }
                                        }

                                        #[cfg(target_os = "macos")]
                                        {
                                            let out = std::process::Command::new("pgrep")
                                                .args(["-f", "sing-box"])
                                                .output();
                                            if let Ok(out) = out {
                                                if out.stdout.is_empty()
                                                    || !out.status.success()
                                                {
                                                    log::error!("sing-box process not found via pgrep (mode={})", mode_str);
                                                    let _ = app_clone.emit(
                                                        "singbox-error",
                                                        "代理核心进程已意外退出。",
                                                    );
                                                    return;
                                                }
                                            }
                                        }

                                        last_health_check = std::time::Instant::now();
                                    }
                                    tokio::time::sleep(std::time::Duration::from_millis(500))
                                        .await;
                                }
                            }
                        } else {
                            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                            break; // Re-open file if seek fails
                        }
                    }
                } else {
                    tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
                }
            }
        });
        *log_guard = Some(log_handle);
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), String> {
        // Kill managed child process
        let mut child_guard = self.child.lock().await;
        if let Some(child) = child_guard.take() {
            let _ = child.kill();
        }

        // Clear elevated PID
        let mut pid_guard = self.elevated_pid.lock().await;
        *pid_guard = None;

        // Platform-specific: kill any lingering sing-box processes
        #[cfg(target_os = "windows")]
        {
            let mut process_guard = self.elevated_process.lock().await;
            *process_guard = None;

            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/IM", "sing-box*.exe", "/T"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }

        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("pkill")
                .args(["-f", "sing-box"])
                .output();
        }

        // Abort log tailing task
        let mut log_guard = self.log_task.lock().await;
        if let Some(task) = log_guard.take() {
            task.abort();
        }

        Ok(())
    }

    pub async fn restart(
        &self,
        app: &AppHandle,
        config_path: &str,
        mode: &str,
    ) -> Result<(), String> {
        self.stop().await?;
        // Small delay to ensure ports are released by OS
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        self.start(app, config_path, mode).await
    }

    /// 检查代理端口是否可连接
    pub async fn check_port(&self, port: u16) -> Result<bool, String> {
        match std::net::TcpStream::connect_timeout(
            &format!("127.0.0.1:{}", port).parse().unwrap(),
            std::time::Duration::from_secs(2),
        ) {
            Ok(_) => Ok(true),
            Err(e) => Err(format!("代理端口 {} 连接失败: {}", port, e)),
        }
    }

    /// 检查代理服务是否健康
    pub async fn check_health(&self, http_port: u16) -> Result<bool, String> {
        // 检查端口是否可连接
        if let Err(e) = self.check_port(http_port).await {
            return Err(e);
        }

        // 检查进程是否在运行
        let child_guard = self.child.lock().await;
        if child_guard.is_none() {
            // May be running as elevated process
            let pid_guard = self.elevated_pid.lock().await;
            if pid_guard.is_none() {
                return Err("代理进程未运行".to_string());
            }
        }

        Ok(true)
    }

    /// 使用 Clash API 更新代理模式 (Rule, Global, Direct)
    pub async fn update_clash_mode(&self, mode: &str) -> Result<(), String> {
        let client = reqwest::Client::new();
        let body = json!({ "mode": mode });

        client
            .patch("http://127.0.0.1:9090/configs")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Clash API 请求失败: {}", e))?;

        Ok(())
    }

    /// 使用 Clash API 更新当前选中的节点
    pub async fn update_clash_proxy(&self, node_id: &str) -> Result<(), String> {
        let client = reqwest::Client::new();
        let body = json!({ "name": node_id });

        client
            .put("http://127.0.0.1:9090/proxies/proxy")
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Clash API 请求失败: {}", e))?;

        Ok(())
    }
}

/// Safety net: ensure sing-box process is cleaned up even on panic/drop
impl Drop for SingBoxManager {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        {
            // Best-effort cleanup — we can't .await in Drop, so use sync approach
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/IM", "sing-box*.exe", "/T"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }

        #[cfg(target_os = "macos")]
        {
            let _ = std::process::Command::new("pkill")
                .args(["-f", "sing-box"])
                .output();
        }
    }
}
