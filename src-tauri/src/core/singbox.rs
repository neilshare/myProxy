use reqwest::StatusCode;
use serde_json::json;
use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_shell::process::CommandChild;
use tauri_plugin_shell::ShellExt;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::Mutex;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct PidRecord {
    pid: u32,
    executable: String,
}

fn pid_file_path(app_config_dir: &Path) -> PathBuf {
    app_config_dir.join("sing-box.pid")
}

fn terminate_process_by_pid(pid: u32) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        unsafe {
            use windows_sys::Win32::Foundation::{CloseHandle, FALSE};
            use windows_sys::Win32::System::Threading::{
                OpenProcess, TerminateProcess, PROCESS_TERMINATE,
            };

            let handle = OpenProcess(PROCESS_TERMINATE, FALSE, pid);
            if handle != 0 {
                if TerminateProcess(handle, 1) == 0 {
                    CloseHandle(handle);
                    return Err(format!("Failed to terminate process {pid}"));
                }
                CloseHandle(handle);
                return Ok(());
            }
            Err(format!("Failed to open process {pid} for termination"))
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let output = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .output()
            .map_err(|error| format!("Failed to execute kill for {pid}: {error}"))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "Failed to terminate {pid}: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        }
    }
}

/// Helper to check if a process is still alive by its handle
#[cfg(target_os = "windows")]
fn is_handle_alive(handle: windows_sys::Win32::Foundation::HANDLE) -> bool {
    if handle == 0 {
        return false;
    }
    unsafe {
        let mut exit_code: u32 = 0;
        // STILL_ACTIVE is 259
        if windows_sys::Win32::System::Threading::GetExitCodeProcess(handle, &mut exit_code) != 0 {
            exit_code == 259
        } else {
            false
        }
    }
}

/// Helper to check if a process is still alive by its PID
fn is_pid_alive(pid: u32) -> bool {
    #[cfg(target_os = "windows")]
    {
        unsafe {
            use windows_sys::Win32::Foundation::{CloseHandle, FALSE};
            use windows_sys::Win32::System::Threading::{
                OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
            };
            // Use limited query info to be more likely to succeed for elevated processes
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
            if handle != 0 {
                let alive = is_handle_alive(handle);
                CloseHandle(handle);
                alive
            } else {
                false
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let result = unsafe { libc::kill(pid as i32, 0) };
        result == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}

fn process_matches_executable(pid: u32, executable: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!("(Get-Process -Id {pid} -ErrorAction SilentlyContinue).Path"),
            ])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .is_some_and(|output| {
                String::from_utf8_lossy(&output.stdout)
                    .trim()
                    .eq_ignore_ascii_case(&executable.to_string_lossy())
            })
    }
    #[cfg(not(target_os = "windows"))]
    {
        let expected = executable.to_string_lossy();
        std::process::Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "command="])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .is_some_and(|output| {
                let command = String::from_utf8_lossy(&output.stdout);
                let command = command.trim();
                command == expected
                    || command
                        .strip_prefix(expected.as_ref())
                        .is_some_and(|suffix| suffix.starts_with(char::is_whitespace))
            })
    }
}

#[cfg(target_os = "macos")]
fn terminate_macos_elevated(pid: u32) -> Result<(), String> {
    let script = format!(
        "kill -TERM {pid}; for i in 1 2 3 4 5; do kill -0 {pid} 2>/dev/null || exit 0; sleep 1; done; kill -KILL {pid}"
    );
    let output = std::process::Command::new("osascript")
        .args([
            "-e",
            &format!("do shell script {:?} with administrator privileges", script),
        ])
        .output()
        .map_err(|error| format!("Failed to stop elevated process: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Failed to stop elevated process: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

fn is_successful_clash_status(status: StatusCode) -> bool {
    status.is_success()
}

async fn ensure_clash_success(resp: reqwest::Response, action: &str) -> Result<(), String> {
    let status = resp.status();
    if is_successful_clash_status(status) {
        return Ok(());
    }

    let body = resp.text().await.unwrap_or_default();
    let detail = if body.trim().is_empty() {
        status.to_string()
    } else {
        format!("{}: {}", status, body.trim())
    };

    Err(format!("Clash API {} failed ({})", action, detail))
}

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
    managed_pid: Mutex<Option<u32>>,
    managed_executable: Mutex<Option<PathBuf>>,
    log_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    health_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// TUN mode elevated process PID (cross-platform)
    elevated_pid: Mutex<Option<u32>>,
    #[cfg(target_os = "macos")]
    elevated_executable: Mutex<Option<PathBuf>>,
    /// Windows-only: elevated process handle for lifecycle management
    #[cfg(target_os = "windows")]
    elevated_process: Mutex<Option<SendHandle>>,
    /// H-2: Clash API secret for authenticated requests
    clash_secret: Mutex<String>,
}

impl SingBoxManager {
    pub fn new() -> Self {
        Self {
            child: Mutex::new(None),
            managed_pid: Mutex::new(None),
            managed_executable: Mutex::new(None),
            log_task: Mutex::new(None),
            health_task: Mutex::new(None),
            elevated_pid: Mutex::new(None),
            #[cfg(target_os = "macos")]
            elevated_executable: Mutex::new(None),
            #[cfg(target_os = "windows")]
            elevated_process: Mutex::new(None),
            clash_secret: Mutex::new(String::new()),
        }
    }

    /// H-2: Set the Clash API secret for this session
    pub async fn set_clash_secret(&self, secret: String) {
        let mut guard = self.clash_secret.lock().await;
        *guard = secret;
    }

    /// H-2: Get the current Clash API secret
    pub async fn get_clash_secret(&self) -> String {
        self.clash_secret.lock().await.clone()
    }

    pub fn cleanup_stale_pid_file(app: &AppHandle) {
        let Ok(app_config_dir) = app.path().app_config_dir() else {
            return;
        };
        let path = pid_file_path(&app_config_dir);
        let Ok(pid_text) = std::fs::read_to_string(&path) else {
            return;
        };
        let Ok(record) = serde_json::from_str::<PidRecord>(&pid_text) else {
            let _ = std::fs::remove_file(&path);
            return;
        };

        #[cfg(target_os = "windows")]
        let identity_matches = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                &format!(
                    "(Get-Process -Id {} -ErrorAction SilentlyContinue).Path",
                    record.pid
                ),
            ])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .is_some_and(|output| {
                let actual = String::from_utf8_lossy(&output.stdout);
                actual.trim().eq_ignore_ascii_case(&record.executable)
            });
        #[cfg(not(target_os = "windows"))]
        let identity_matches =
            process_matches_executable(record.pid, std::path::Path::new(&record.executable));

        if identity_matches {
            log::warn!("Cleaning verified stale sing-box process: {}", record.pid);
            #[cfg(target_os = "macos")]
            let termination = terminate_macos_elevated(record.pid);
            #[cfg(not(target_os = "macos"))]
            let termination = terminate_process_by_pid(record.pid);
            if let Err(error) = termination {
                log::error!("Stale process cleanup failed: {error}");
                return;
            }
        } else {
            log::warn!("Refusing to terminate unverified stale PID {}", record.pid);
        }
        let _ = std::fs::remove_file(&path);
    }

    fn write_pid_file(app: &AppHandle, pid: u32, executable: &Path) -> Result<(), String> {
        let app_config_dir = app
            .path()
            .app_config_dir()
            .map_err(|error| format!("Failed to resolve PID record directory: {error}"))?;
        let record = PidRecord {
            pid,
            executable: executable.to_string_lossy().to_string(),
        };
        let contents = serde_json::to_vec_pretty(&record)
            .map_err(|error| format!("Failed to serialize PID record: {error}"))?;
        crate::core::storage::atomic_write(&pid_file_path(&app_config_dir), &contents, true)
    }

    pub fn remove_pid_file(app: &AppHandle) {
        if let Ok(app_config_dir) = app.path().app_config_dir() {
            let _ = std::fs::remove_file(pid_file_path(&app_config_dir));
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
        self.stop().await?;
        Self::cleanup_stale_pid_file(app);
        // Small delay to release port handles
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

        // 1. Verify config file exists and is valid JSON
        let config_content =
            std::fs::read_to_string(config_path).map_err(|e| format!("无法读取配置文件: {}", e))?;
        serde_json::from_str::<serde_json::Value>(&config_content)
            .map_err(|e| format!("配置文件无效: {}", e))?;

        let mut child_guard = self.child.lock().await;
        if let Some(child) = child_guard.take() {
            child
                .kill()
                .map_err(|error| format!("Failed to stop previous sidecar: {error}"))?;
        }

        let mut log_guard = self.log_task.lock().await;
        if let Some(task) = log_guard.take() {
            task.abort();
        }

        let app_clone = app.clone();
        let log_path = app.path().app_config_dir().unwrap().join("box.log");

        let log_append = |msg: &str| {
            let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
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
        // Pre-create the engine log as the desktop user. Elevated sing-box can
        // write it without making the health monitor depend on a root:0600 file.
        crate::core::storage::atomic_write(&app_config_dir.join("engine.log"), b"", true)?;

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
                    ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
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
                            log::info!("Elevated sing-box started, hProcess: {:?}", info.hProcess);
                            let pid =
                                windows_sys::Win32::System::Threading::GetProcessId(info.hProcess);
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
                    Self::write_pid_file(app, p, &singbox_path)?;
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
                    let output = std::process::Command::new("osascript")
                        .arg("-e")
                        .arg("on run argv")
                        .arg("-e")
                        .arg("do shell script \"umask 077; \" & (quoted form of item 1 of argv) & \" run -c \" & (quoted form of item 2 of argv) & \" >/dev/null 2>&1 & echo $!\" with administrator privileges")
                        .arg("-e")
                        .arg("end run")
                        .arg(&singbox_path)
                        .arg(config_path)
                        .output()
                        .map_err(|error| format!("提权启动失败: {error}"))?;
                    if output.status.success() {
                        let pid = String::from_utf8_lossy(&output.stdout)
                            .trim()
                            .parse::<u32>()
                            .map_err(|error| format!("无法解析提权 sing-box PID: {error}"))?;
                        let mut pid_guard = self.elevated_pid.lock().await;
                        *pid_guard = Some(pid);
                        *self.elevated_executable.lock().await = Some(singbox_path.clone());
                        Self::write_pid_file(app, pid, &singbox_path)?;
                        log_append(&format!(
                            "sing-box TUN 模式已提权启动, verified child PID: {}",
                            pid
                        ));
                    } else {
                        return Err(format!(
                            "提权启动失败: {}",
                            String::from_utf8_lossy(&output.stderr).trim()
                        ));
                    }
                } else {
                    // Already root — launch directly via sidecar
                    log::info!("Already root, spawning sing-box sidecar directly for TUN");
                    let singbox_path = Self::resolve_singbox_path(app)?;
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
                    *self.managed_pid.lock().await = Some(child.pid());
                    *self.managed_executable.lock().await = Some(singbox_path);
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
                let singbox_path = Self::resolve_singbox_path(app)?;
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
                *self.managed_pid.lock().await = Some(child.pid());
                *self.managed_executable.lock().await = Some(singbox_path);
                *child_guard = Some(child);
            }
        } else {
            // ── System proxy / normal mode — no elevation needed ──
            log::info!("Spawning sing-box sidecar process");
            log_append("Spawning sidecar process...");
            let singbox_path = Self::resolve_singbox_path(app)?;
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
            let child_pid = child.pid();
            *self.managed_pid.lock().await = Some(child_pid);
            *self.managed_executable.lock().await = Some(singbox_path.clone());
            *child_guard = Some(child);
            #[cfg(target_os = "windows")]
            Self::write_pid_file(app, child_pid, &singbox_path)?;
            log_append("Sidecar process spawned successfully.");
        }

        // ── Log tailing + health monitoring task ──
        let mode_str = mode.to_string();

        #[cfg(target_os = "windows")]
        let (target_pid, target_handle) = {
            let pid_guard = self.elevated_pid.lock().await;
            let process_guard = self.elevated_process.lock().await;

            let mut pid = *pid_guard;
            let handle = *process_guard;

            // If not an elevated process, try to get PID from the sidecar child
            if pid.is_none() {
                let child_guard = self.child.lock().await;
                if let Some(child) = &*child_guard {
                    pid = Some(child.pid());
                }
            }

            (pid, handle)
        };

        #[cfg(not(target_os = "windows"))]
        let target_pid = {
            let pid_guard = self.elevated_pid.lock().await;
            let mut pid = *pid_guard;

            if pid.is_none() {
                let child_guard = self.child.lock().await;
                if let Some(child) = &*child_guard {
                    pid = Some(child.pid());
                }
            }

            pid
        };

        // For system mode, wait a bit for the process to start listening
        if mode_str == "system" {
            log::info!("等待sing-box进程启动并监听端口...");
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }

        let engine_log_path = app.path().app_config_dir().unwrap().join("engine.log");
        let engine_log_path_clone = engine_log_path.clone();

        let health_app = app.clone();
        let health_mode = mode_str.clone();
        let health_handle = tokio::spawn(async move {
            let mut failures = 0;
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(15)).await;
                let alive = {
                    #[cfg(target_os = "windows")]
                    {
                        if let Some(handle) = target_handle {
                            is_handle_alive(handle.0)
                        } else {
                            target_pid.is_some_and(is_pid_alive)
                        }
                    }
                    #[cfg(not(target_os = "windows"))]
                    {
                        target_pid.is_some_and(is_pid_alive)
                    }
                };
                if alive {
                    failures = 0;
                    continue;
                }
                failures += 1;
                if failures >= 2 {
                    log::error!("Independent process health check failed (mode={health_mode})");
                    tokio::spawn(async move {
                        crate::commands::proxy::handle_runtime_failure(
                            health_app,
                            "代理核心进程已意外退出。".to_string(),
                        )
                        .await;
                    });
                    return;
                }
            }
        });
        *self.health_task.lock().await = Some(health_handle);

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
                let failure_app = app_clone.clone();
                tokio::spawn(async move {
                    crate::commands::proxy::handle_runtime_failure(
                        failure_app,
                        "启动超时：日志文件未生成".to_string(),
                    )
                    .await;
                });
                return;
            }

            let mut pos = 0u64;
            let mut last_health_check = std::time::Instant::now();
            let mut health_failure_count = 0;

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
                                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                                }
                                _ => {
                                    // ── Periodic health check every 15 seconds ──
                                    if last_health_check.elapsed().as_secs() >= 15 {
                                        let is_alive = {
                                            #[cfg(target_os = "windows")]
                                            {
                                                // Priority 1: Check by direct handle if available
                                                if let Some(h) = target_handle {
                                                    is_handle_alive(h.0)
                                                } else if let Some(pid) = target_pid {
                                                    // Priority 2: Check by PID
                                                    is_pid_alive(pid)
                                                } else {
                                                    false
                                                }
                                            }
                                            #[cfg(not(target_os = "windows"))]
                                            {
                                                if let Some(pid) = target_pid {
                                                    is_pid_alive(pid)
                                                } else {
                                                    false
                                                }
                                            }
                                        };

                                        if !is_alive {
                                            health_failure_count += 1;
                                            // Allow 2 consecutive failures to avoid transient issues
                                            if health_failure_count >= 2 {
                                                log::error!("sing-box process health check failed (mode={})", mode_str);
                                                let failure_app = app_clone.clone();
                                                tokio::spawn(async move {
                                                    crate::commands::proxy::handle_runtime_failure(
                                                        failure_app,
                                                        "代理核心进程已意外退出。".to_string(),
                                                    )
                                                    .await;
                                                });
                                                return;
                                            }
                                        } else {
                                            health_failure_count = 0;
                                        }

                                        last_health_check = std::time::Instant::now();
                                    }

                                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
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

    /// H-4: Stop sing-box using precise PID/handle — never kill by process name
    pub async fn stop(&self) -> Result<(), String> {
        // 1. Kill managed sidecar child process (Tauri-managed)
        let mut child_guard = self.child.lock().await;
        if let Some(child) = child_guard.take() {
            log::info!("Killing managed sidecar child process");
            if let Err(error) = child.kill() {
                return Err(format!("Failed to kill managed sidecar: {error}"));
            }
            *self.managed_pid.lock().await = None;
            *self.managed_executable.lock().await = None;
        } else {
            let pid = *self.managed_pid.lock().await;
            let executable = self.managed_executable.lock().await.clone();
            if let (Some(pid), Some(executable)) = (pid, executable) {
                if is_pid_alive(pid) {
                    if !process_matches_executable(pid, &executable) {
                        return Err(format!(
                            "Refusing to terminate unverified managed PID {pid}"
                        ));
                    }
                    terminate_process_by_pid(pid)?;
                }
                *self.managed_pid.lock().await = None;
                *self.managed_executable.lock().await = None;
            }
        }

        // 2. Kill elevated process precisely by handle/PID
        #[cfg(target_os = "windows")]
        {
            let mut process_guard = self.elevated_process.lock().await;
            let had_handle = if let Some(handle) = process_guard.take() {
                log::info!("Terminating elevated process via Windows handle");
                unsafe {
                    if windows_sys::Win32::System::Threading::TerminateProcess(handle.0, 1) == 0 {
                        windows_sys::Win32::Foundation::CloseHandle(handle.0);
                        return Err("Failed to terminate elevated process handle".to_string());
                    }
                    windows_sys::Win32::Foundation::CloseHandle(handle.0);
                }
                true
            } else {
                false
            };

            let pid_guard = self.elevated_pid.lock().await;
            if !had_handle {
                if let Some(pid) = *pid_guard {
                    log::info!("Terminating elevated process via saved PID: {}", pid);
                    terminate_process_by_pid(pid)?;
                }
            }
        }

        // 3. Kill elevated process by PID on non-Windows platforms
        #[cfg(not(target_os = "windows"))]
        {
            let pid_guard = self.elevated_pid.lock().await;
            if let Some(pid) = *pid_guard {
                if !is_pid_alive(pid) {
                    log::info!("Elevated process {pid} has already exited");
                } else {
                    #[cfg(target_os = "macos")]
                    {
                        let expected = self.elevated_executable.lock().await.clone();
                        let matches = expected
                            .as_ref()
                            .is_some_and(|path| process_matches_executable(pid, path));
                        if !matches {
                            return Err(format!(
                                "Refusing to terminate unverified elevated PID {pid}"
                            ));
                        }
                        terminate_macos_elevated(pid)?;
                        *self.elevated_executable.lock().await = None;
                    }
                    #[cfg(not(target_os = "macos"))]
                    terminate_process_by_pid(pid)?;
                }
            }
        }

        // 4. Clear elevated PID
        let mut pid_guard = self.elevated_pid.lock().await;
        *pid_guard = None;

        // 5. Abort log tailing task
        let mut log_guard = self.log_task.lock().await;
        if let Some(task) = log_guard.take() {
            task.abort();
        }
        let mut health_guard = self.health_task.lock().await;
        if let Some(task) = health_guard.take() {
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
        self.check_port(http_port).await?;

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

    /// H-2: Build an authenticated reqwest client for Clash API calls
    async fn clash_client(&self) -> reqwest::Client {
        reqwest::Client::new()
    }

    /// H-2: Build authorization header value
    async fn clash_auth_header(&self) -> String {
        let secret = self.clash_secret.lock().await;
        format!("Bearer {}", *secret)
    }

    /// 使用 Clash API 更新代理模式 (Rule, Global, Direct)
    pub async fn update_clash_mode(&self, mode: &str) -> Result<(), String> {
        let client = self.clash_client().await;
        let auth = self.clash_auth_header().await;
        let body = json!({ "mode": mode });

        let resp = client
            .patch("http://127.0.0.1:9090/configs")
            .header("Authorization", &auth)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Clash API 请求失败: {}", e))?;

        ensure_clash_success(resp, "update mode").await
    }

    /// H-1: Use Clash API to select a node within the selector outbound
    /// node_tag should be the outbound tag (e.g. "node-abc123")
    pub async fn update_clash_proxy(&self, node_tag: &str) -> Result<(), String> {
        let client = self.clash_client().await;
        let auth = self.clash_auth_header().await;
        let body = json!({ "name": node_tag });

        let resp = client
            .put("http://127.0.0.1:9090/proxies/proxy")
            .header("Authorization", &auth)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("Clash API 请求失败: {}", e))?;

        ensure_clash_success(resp, "select proxy").await
    }

    /// H-2: Fetch traffic data with authentication
    pub async fn get_traffic_url(&self) -> (String, String) {
        let auth = self.clash_auth_header().await;
        ("http://127.0.0.1:9090/traffic".to_string(), auth)
    }

    /// H-2: Fetch connections data with authentication
    pub async fn get_connections_url(&self) -> (String, String) {
        let auth = self.clash_auth_header().await;
        ("http://127.0.0.1:9090/connections".to_string(), auth)
    }
}

/// H-4: Safety net — use precise PID/handle cleanup, never kill by process name
impl Default for SingBoxManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for SingBoxManager {
    fn drop(&mut self) {
        // Try to kill managed sidecar child
        if let Ok(mut guard) = self.child.try_lock() {
            if let Some(child) = guard.take() {
                let _ = child.kill();
            }
        }

        #[cfg(target_os = "windows")]
        {
            // Terminate elevated process via saved handle
            if let Ok(mut guard) = self.elevated_process.try_lock() {
                if let Some(handle) = guard.take() {
                    unsafe {
                        windows_sys::Win32::System::Threading::TerminateProcess(handle.0, 1);
                        windows_sys::Win32::Foundation::CloseHandle(handle.0);
                    }
                }
            }
        }

        #[cfg(target_os = "macos")]
        {
            // Kill elevated process by saved PID
            if let Ok(guard) = self.elevated_pid.try_lock() {
                if let Some(pid) = *guard {
                    let _ = std::process::Command::new("kill")
                        .args(["-9", &pid.to_string()])
                        .output();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clash_api_status_must_be_successful() {
        assert!(is_successful_clash_status(reqwest::StatusCode::NO_CONTENT));
        assert!(is_successful_clash_status(reqwest::StatusCode::OK));

        assert!(!is_successful_clash_status(
            reqwest::StatusCode::UNAUTHORIZED
        ));
        assert!(!is_successful_clash_status(reqwest::StatusCode::NOT_FOUND));
        assert!(!is_successful_clash_status(
            reqwest::StatusCode::INTERNAL_SERVER_ERROR
        ));
    }

    #[test]
    fn pid_file_path_lives_in_app_config_dir() {
        let path = pid_file_path(std::path::Path::new("C:/tmp/myproxy"));
        assert_eq!(
            path,
            std::path::Path::new("C:/tmp/myproxy").join("sing-box.pid")
        );
    }
}
