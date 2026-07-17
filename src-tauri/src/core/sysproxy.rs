#[cfg(target_os = "windows")]
use winreg::enums::*;
#[cfg(target_os = "windows")]
use winreg::RegKey;

#[cfg(target_os = "windows")]
use windows_sys::Win32::Networking::WinInet::{
    InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
};
#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
};

/// Store the previous system proxy state for restoration
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ProxyState {
    pub enabled: bool,
    pub server: Option<String>,
    pub override_list: Option<String>,
    #[cfg(target_os = "macos")]
    macos_services: Vec<MacServiceProxyState>,
}

#[cfg(any(target_os = "windows", test))]
#[derive(Debug, PartialEq, Eq)]
enum RegistryValueRestore {
    Set(String),
    Delete,
}

#[cfg(any(target_os = "windows", test))]
fn windows_string_restore_plan(state: &ProxyState) -> (RegistryValueRestore, RegistryValueRestore) {
    let action = |value: &Option<String>| match value {
        Some(value) => RegistryValueRestore::Set(value.clone()),
        None => RegistryValueRestore::Delete,
    };
    (action(&state.server), action(&state.override_list))
}

#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct MacProxyEndpoint {
    enabled: bool,
    host: Option<String>,
    port: Option<String>,
}

#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct MacServiceProxyState {
    service: String,
    web: MacProxyEndpoint,
    secure_web: MacProxyEndpoint,
    bypass_domains: Vec<String>,
}

const PROXY_STATE_FILE: &str = "system-proxy-state.json";

pub fn persist_proxy_state(app: &tauri::AppHandle, state: &ProxyState) -> Result<(), String> {
    use tauri::Manager;
    let directory = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Failed to resolve config directory: {error}"))?;
    let contents = serde_json::to_vec_pretty(state)
        .map_err(|error| format!("Failed to serialize system proxy state: {error}"))?;
    crate::core::storage::atomic_write(&directory.join(PROXY_STATE_FILE), &contents, true)
}

pub fn remove_persisted_proxy_state(app: &tauri::AppHandle) -> Result<(), String> {
    use tauri::Manager;
    let path = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Failed to resolve config directory: {error}"))?
        .join(PROXY_STATE_FILE);
    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("Failed to remove {}: {error}", path.display())),
    }
}

pub fn recover_persisted_proxy_state(app: &tauri::AppHandle) -> Result<bool, String> {
    let Some(state) = load_persisted_proxy_state(app)? else {
        return Ok(false);
    };
    restore_proxy_state(Some(state))?;
    remove_persisted_proxy_state(app)?;
    Ok(true)
}

pub fn load_persisted_proxy_state(app: &tauri::AppHandle) -> Result<Option<ProxyState>, String> {
    use tauri::Manager;
    let path = app
        .path()
        .app_config_dir()
        .map_err(|error| format!("Failed to resolve config directory: {error}"))?
        .join(PROXY_STATE_FILE);
    let contents = match std::fs::read(&path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Failed to read {}: {error}", path.display())),
    };
    let state = serde_json::from_slice(&contents)
        .map_err(|error| format!("Invalid persisted system proxy state: {error}"))?;
    Ok(Some(state))
}

// ============================================================
// macOS helper functions
// ============================================================

/// macOS: Get all active network service names (Wi-Fi, Ethernet, etc.)
#[cfg(target_os = "macos")]
fn get_active_network_services() -> Result<Vec<String>, String> {
    let output = std::process::Command::new("networksetup")
        .arg("-listallnetworkservices")
        .output()
        .map_err(|e| format!("无法执行 networksetup: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let services: Vec<String> = stdout
        .lines()
        .skip(1) // First line is "An asterisk (*) denotes..."
        .filter(|line| !line.starts_with('*') && !line.trim().is_empty())
        .map(|s| s.trim().to_string())
        .collect();

    if services.is_empty() {
        Ok(vec!["Wi-Fi".to_string()])
    } else {
        Ok(services)
    }
}

/// macOS: Parse proxy address string into (host, port)
/// Input can be "127.0.0.1:7890" or "http=127.0.0.1:7890;https=127.0.0.1:7890"
#[cfg(target_os = "macos")]
fn parse_proxy_host_port(server: &str) -> Result<(String, String), String> {
    let addr = if server.contains('=') {
        server
            .split(';')
            .find(|p| p.starts_with("http="))
            .and_then(|p| p.split('=').nth(1))
            .unwrap_or(server)
    } else {
        server
    };

    let parts: Vec<&str> = addr.rsplitn(2, ':').collect();
    if parts.len() == 2 {
        Ok((parts[1].to_string(), parts[0].to_string()))
    } else {
        Err(format!("无效的代理地址格式: {}", server))
    }
}

#[cfg(target_os = "macos")]
fn read_macos_proxy(service: &str, command: &str) -> Result<MacProxyEndpoint, String> {
    let output = std::process::Command::new("networksetup")
        .args([command, service])
        .output()
        .map_err(|e| format!("无法读取 {service} 代理设置: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "无法读取 {service} 代理设置: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let value = |name: &str| {
        stdout.lines().find_map(|line| {
            let (key, value) = line.split_once(':')?;
            (key.trim() == name).then(|| value.trim().to_string())
        })
    };

    Ok(MacProxyEndpoint {
        enabled: value("Enabled").is_some_and(|value| value == "Yes"),
        host: value("Server").filter(|value| !value.is_empty()),
        port: value("Port").filter(|value| value != "0" && !value.is_empty()),
    })
}

#[cfg(target_os = "macos")]
fn read_macos_bypass_domains(service: &str) -> Result<Vec<String>, String> {
    let output = std::process::Command::new("networksetup")
        .args(["-getproxybypassdomains", service])
        .output()
        .map_err(|e| format!("无法读取 {service} 代理绕过列表: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "无法读取 {service} 代理绕过列表: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("There aren't any"))
        .map(ToOwned::to_owned)
        .collect())
}

#[cfg(target_os = "macos")]
fn run_networksetup(args: &[&str]) -> Result<(), String> {
    let output = std::process::Command::new("networksetup")
        .args(args)
        .output()
        .map_err(|e| format!("无法执行 networksetup: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

#[cfg(target_os = "macos")]
fn restore_macos_endpoint(
    service: &str,
    endpoint: &MacProxyEndpoint,
    set_command: &str,
    state_command: &str,
) -> Result<(), String> {
    if let (Some(host), Some(port)) = (&endpoint.host, &endpoint.port) {
        run_networksetup(&[set_command, service, host, port])?;
    }
    run_networksetup(&[
        state_command,
        service,
        if endpoint.enabled { "on" } else { "off" },
    ])
}

// ============================================================
// broadcast_settings_change
// ============================================================

/// Broadcast a system-wide setting refresh to allow browsers to pick up proxy settings immediately
#[cfg(target_os = "windows")]
fn broadcast_settings_change() {
    unsafe {
        // 1. Use WinINet API to notify
        InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_SETTINGS_CHANGED,
            std::ptr::null_mut(),
            0,
        );
        InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_REFRESH,
            std::ptr::null_mut(),
            0,
        );

        // 2. Broadcast WM_SETTINGCHANGE message to all windows
        // This is necessary for applications like Chrome or Edge to pick up changes immediately
        let param_str = "Internet Settings";
        let mut param: Vec<u16> = param_str.encode_utf16().collect();
        param.push(0); // Explicit null termination

        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            param.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            2000, // Increase timeout to 2 seconds
            std::ptr::null_mut(),
        );
    }
}

// ============================================================
// check_proxy_permissions
// ============================================================

/// Check if we have permission to modify system proxy settings
pub fn check_proxy_permissions() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        match hkcu.open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            KEY_WRITE | KEY_QUERY_VALUE,
        ) {
            Ok(_) => Ok(()),
            Err(e) => Err(format!("缺少修改系统代理的权限: {}", e)),
        }
    }
    #[cfg(target_os = "macos")]
    {
        // Verify networksetup is available and executable
        match std::process::Command::new("networksetup")
            .arg("-listallnetworkservices")
            .output()
        {
            Ok(output) if output.status.success() => Ok(()),
            Ok(output) => Err(format!(
                "networksetup 执行失败: {}",
                String::from_utf8_lossy(&output.stderr)
            )),
            Err(e) => Err(format!("无法执行 networksetup: {}", e)),
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok(())
    }
}

// ============================================================
// save_proxy_state
// ============================================================

/// Save the current system proxy state
pub fn save_proxy_state() -> Result<ProxyState, String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                KEY_READ,
            )
            .map_err(|e| format!("无法读取代理设置: {}", e))?;

        let enabled: u32 = key.get_value::<u32, _>("ProxyEnable").unwrap_or(0u32);
        let server: Option<String> = key.get_value::<String, _>("ProxyServer").ok();
        let override_list: Option<String> = key.get_value::<String, _>("ProxyOverride").ok();

        Ok(ProxyState {
            enabled: enabled == 1,
            server,
            override_list,
        })
    }
    #[cfg(target_os = "macos")]
    {
        let services = get_active_network_services()?;
        let mut macos_services = Vec::with_capacity(services.len());
        for service in services {
            macos_services.push(MacServiceProxyState {
                web: read_macos_proxy(&service, "-getwebproxy")?,
                secure_web: read_macos_proxy(&service, "-getsecurewebproxy")?,
                bypass_domains: read_macos_bypass_domains(&service)?,
                service,
            });
        }

        let first = macos_services.first();
        let enabled = first.is_some_and(|state| state.web.enabled);
        let full_server = first.and_then(|state| match (&state.web.host, &state.web.port) {
            (Some(host), Some(port)) => Some(format!("{host}:{port}")),
            _ => None,
        });
        log::info!(
            "macOS saved proxy state for {} services",
            macos_services.len()
        );
        Ok(ProxyState {
            enabled,
            server: full_server,
            override_list: None,
            macos_services,
        })
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok(ProxyState::default())
    }
}

// ============================================================
// restore_proxy_state
// ============================================================

/// Restore the saved system proxy state
pub fn restore_proxy_state(state: Option<ProxyState>) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if let Some(state) = state {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = hkcu
                .open_subkey_with_flags(
                    r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                    KEY_WRITE | KEY_QUERY_VALUE,
                )
                .map_err(|e| format!("无法打开注册表键: {}", e))?;

            let (server_action, override_action) = windows_string_restore_plan(&state);
            match server_action {
                RegistryValueRestore::Set(server) => key
                    .set_value("ProxyServer", &server)
                    .map_err(|e| format!("无法设置ProxyServer: {e}"))?,
                RegistryValueRestore::Delete => match key.delete_value("ProxyServer") {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(format!("无法删除ProxyServer: {error}")),
                },
            }
            match override_action {
                RegistryValueRestore::Set(override_list) => key
                    .set_value("ProxyOverride", &override_list)
                    .map_err(|e| format!("无法设置ProxyOverride: {e}"))?,
                RegistryValueRestore::Delete => match key.delete_value("ProxyOverride") {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(format!("无法删除ProxyOverride: {error}")),
                },
            }
            key.set_value("ProxyEnable", &u32::from(state.enabled))
                .map_err(|e| format!("无法设置ProxyEnable: {e}"))?;

            broadcast_settings_change();
            log::info!("已恢复原始系统代理设置");
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(state) = state {
            let mut errors = Vec::new();
            for service_state in &state.macos_services {
                let service = service_state.service.as_str();
                if let Err(error) = restore_macos_endpoint(
                    service,
                    &service_state.web,
                    "-setwebproxy",
                    "-setwebproxystate",
                ) {
                    errors.push(format!("{service} web proxy: {error}"));
                }
                if let Err(error) = restore_macos_endpoint(
                    service,
                    &service_state.secure_web,
                    "-setsecurewebproxy",
                    "-setsecurewebproxystate",
                ) {
                    errors.push(format!("{service} secure web proxy: {error}"));
                }

                let mut bypass_args = vec!["-setproxybypassdomains", service];
                if service_state.bypass_domains.is_empty() {
                    bypass_args.push("Empty");
                } else {
                    bypass_args.extend(service_state.bypass_domains.iter().map(String::as_str));
                }
                if let Err(error) = run_networksetup(&bypass_args) {
                    errors.push(format!("{service} bypass domains: {error}"));
                }
            }
            if !errors.is_empty() {
                return Err(format!(
                    "Failed to fully restore macOS proxy: {}",
                    errors.join("; ")
                ));
            }
            log::info!(
                "Restored proxy settings for {} macOS services",
                state.macos_services.len()
            );
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok(())
    }
}

// ============================================================
// verify_system_proxy
// ============================================================

/// Verify that system proxy settings are correctly applied
pub fn verify_system_proxy(expected_server: &str, expected_enabled: bool) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                KEY_READ,
            )
            .map_err(|e| format!("无法读取代理设置进行验证: {}", e))?;

        let enabled: u32 = key
            .get_value::<u32, _>("ProxyEnable")
            .map_err(|e| format!("无法读取ProxyEnable: {}", e))?;
        let server: Option<String> = key.get_value::<String, _>("ProxyServer").ok();

        let is_enabled = enabled == 1;

        // Match logic that handles both "ip:port" and "http=ip:port;https=ip:port"
        let server_match = match (server, expected_server) {
            (Some(s), expected) if !expected.is_empty() => {
                let s_lower = s.to_lowercase();
                let exp_lower = expected.to_lowercase();
                s_lower == exp_lower || exp_lower.contains(&s_lower) || s_lower.contains(&exp_lower)
            }
            (None, expected) => expected.is_empty(),
            (Some(s), "") => s.trim().is_empty(),
            _ => false,
        };

        let registry_match = is_enabled == expected_enabled && server_match;

        // If it should be enabled, also verify we can actually connect to the local proxy listener
        if registry_match && expected_enabled && !expected_server.is_empty() {
            // Extract IP:Port from possible "http=127.0.0.1:7890;..."
            let target = if expected_server.contains('=') {
                expected_server
                    .split(';')
                    .find(|part| part.starts_with("http="))
                    .and_then(|part| part.split('=').nth(1))
                    .unwrap_or(expected_server)
            } else {
                expected_server
            };

            // Test TCP connection to the proxy port
            match std::net::TcpStream::connect_timeout(
                &target
                    .parse()
                    .map_err(|_| format!("Invalid proxy address format: {}", target))?,
                std::time::Duration::from_secs(2), // 增加超时时间到2秒
            ) {
                Ok(_) => {
                    log::info!("Proxy connection test successful for {}", target);
                    Ok(true)
                }
                Err(e) => {
                    log::warn!("Proxy connection test failed for {}: {}", target, e);
                    Ok(false)
                }
            }
        } else {
            Ok(registry_match)
        }
    }
    #[cfg(target_os = "macos")]
    {
        let services = get_active_network_services().unwrap_or_else(|_| vec!["Wi-Fi".to_string()]);
        let service = services
            .first()
            .cloned()
            .unwrap_or_else(|| "Wi-Fi".to_string());

        let output = std::process::Command::new("networksetup")
            .args(["-getwebproxy", &service])
            .output()
            .map_err(|e| format!("验证代理设置失败: {}", e))?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let is_enabled = stdout
            .lines()
            .any(|l| l.trim().starts_with("Enabled:") && l.contains("Yes"));

        if expected_enabled && !expected_server.is_empty() {
            if is_enabled {
                // Also verify proxy port is reachable
                let target = if expected_server.contains('=') {
                    expected_server
                        .split(';')
                        .find(|p| p.starts_with("http="))
                        .and_then(|p| p.split('=').nth(1))
                        .unwrap_or(expected_server)
                } else {
                    expected_server
                };

                match std::net::TcpStream::connect_timeout(
                    &target
                        .parse()
                        .map_err(|_| format!("Invalid address: {}", target))?,
                    std::time::Duration::from_secs(2),
                ) {
                    Ok(_) => {
                        log::info!("macOS proxy verification ok for {}", target);
                        Ok(true)
                    }
                    Err(e) => {
                        log::warn!("macOS proxy port unreachable: {}", e);
                        Ok(false)
                    }
                }
            } else {
                Ok(false)
            }
        } else {
            Ok(is_enabled == expected_enabled)
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok(true)
    }
}

// ============================================================
// enable_system_proxy
// ============================================================

pub fn enable_system_proxy(server: &str, bypass: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        // Note: The caller should save the state if needed before calling this.

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                KEY_WRITE | KEY_QUERY_VALUE,
            )
            .map_err(|e| format!("Failed to open registry key: {}", e))?;

        key.set_value("ProxyEnable", &1u32)
            .map_err(|e| format!("Failed to set ProxyEnable: {}", e))?;
        key.set_value("ProxyServer", &server)
            .map_err(|e| format!("Failed to set ProxyServer: {}", e))?;
        if !bypass.is_empty() {
            key.set_value("ProxyOverride", &bypass)
                .map_err(|e| format!("Failed to set ProxyOverride: {}", e))?;
        }

        broadcast_settings_change();

        // Verify the settings were applied
        let max_retries = 3;
        for attempt in 1..=max_retries {
            match verify_system_proxy(server, true) {
                Ok(true) => {
                    log::info!("System proxy enabled and verified successfully");
                    return Ok(());
                }
                Ok(false) => {
                    if attempt == max_retries {
                        return Err("系统代理设置验证失败".to_string());
                    }
                    log::warn!(
                        "Proxy verification failed, retrying ({}/{})",
                        attempt,
                        max_retries
                    );
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
                Err(e) => {
                    return Err(format!("验证系统代理时出错: {}", e));
                }
            }
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let (host, port) = parse_proxy_host_port(server)?;
        let services = get_active_network_services()?;

        let bypass_domains: Vec<&str> = bypass
            .split(';')
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && *s != "<local>")
            .collect();

        for svc in &services {
            // HTTP proxy
            run_networksetup(&["-setwebproxy", svc, &host, &port])?;
            run_networksetup(&["-setwebproxystate", svc, "on"])?;

            // HTTPS proxy
            run_networksetup(&["-setsecurewebproxy", svc, &host, &port])?;
            run_networksetup(&["-setsecurewebproxystate", svc, "on"])?;

            // Bypass domains
            if !bypass_domains.is_empty() {
                let mut args: Vec<&str> = vec!["-setproxybypassdomains", svc];
                args.extend(&bypass_domains);
                run_networksetup(&args)?;
            }
        }

        log::info!("macOS 系统代理已启用: {}:{}", host, port);

        // Brief delay then verify
        std::thread::sleep(std::time::Duration::from_millis(300));
        match verify_system_proxy(server, true) {
            Ok(true) => {
                log::info!("macOS 系统代理验证成功");
                Ok(())
            }
            Ok(false) => Err("macOS system proxy verification failed".to_string()),
            Err(e) => Err(format!("验证 macOS 系统代理时出错: {e}")),
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok(())
    }
}

// ============================================================
// disable_system_proxy
// ============================================================

pub fn disable_system_proxy() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                KEY_WRITE | KEY_QUERY_VALUE,
            )
            .map_err(|e| format!("Failed to open registry key: {}", e))?;

        key.set_value("ProxyEnable", &0u32)
            .map_err(|e| format!("Failed to set ProxyEnable: {}", e))?;

        // Also clear server and override to ensure clean state
        let _ = key.delete_value("ProxyServer");
        let _ = key.delete_value("ProxyOverride");

        broadcast_settings_change();

        // Verify the settings were applied
        let max_retries = 3;
        for attempt in 1..=max_retries {
            match verify_system_proxy("", false) {
                Ok(true) => {
                    log::info!("System proxy disabled and verified successfully");
                    return Ok(());
                }
                Ok(false) => {
                    if attempt == max_retries {
                        return Err("系统代理禁用验证失败".to_string());
                    }
                    log::warn!(
                        "Proxy disable verification failed, retrying ({}/{})",
                        attempt,
                        max_retries
                    );
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
                Err(e) => {
                    return Err(format!("验证系统代理禁用时出错: {}", e));
                }
            }
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let services = get_active_network_services()?;
        for svc in &services {
            run_networksetup(&["-setwebproxystate", svc, "off"])?;
            run_networksetup(&["-setsecurewebproxystate", svc, "off"])?;
        }
        log::info!("macOS 系统代理已禁用");
        Ok(())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok(())
    }
}

// ============================================================
// Auto-start management
// ============================================================

/// Set auto-start on system boot
pub fn enable_auto_start(app_path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_WRITE)
            .map_err(|e| format!("无法打开开机启动项: {}", e))?;

        let command = format!("\"{}\"", app_path);

        key.set_value("myProxy", &command)
            .map_err(|e| e.to_string())?;
        log::info!("已设置开机自启动: {}", app_path);
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let home = dirs::home_dir().ok_or("无法获取用户主目录")?;
        let agents_dir = home.join("Library/LaunchAgents");
        std::fs::create_dir_all(&agents_dir)
            .map_err(|e| format!("无法创建 LaunchAgents 目录: {}", e))?;

        let plist_path = agents_dir.join("com.myproxy.desktop.plist");
        let plist_content = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.myproxy.desktop</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <false/>
</dict>
</plist>"#,
            app_path
        );

        std::fs::write(&plist_path, plist_content)
            .map_err(|e| format!("无法写入 LaunchAgent plist: {}", e))?;

        // Load into launchd
        let _ = std::process::Command::new("launchctl")
            .args(["load", plist_path.to_str().unwrap_or("")])
            .output();

        log::info!("macOS 开机自启已设置: {:?}", plist_path);
        Ok(())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok(())
    }
}

/// Remove auto-start from system boot
pub fn disable_auto_start() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu
            .open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                KEY_SET_VALUE | KEY_QUERY_VALUE,
            )
            .map_err(|e| e.to_string())?;

        let _ = key.delete_value("myProxy");
        log::info!("已移除开机自启动");
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let home = dirs::home_dir().ok_or("无法获取用户主目录")?;
        let plist_path = home.join("Library/LaunchAgents/com.myproxy.desktop.plist");

        if plist_path.exists() {
            // Unload from launchd first
            let _ = std::process::Command::new("launchctl")
                .args(["unload", plist_path.to_str().unwrap_or("")])
                .output();
            let _ = std::fs::remove_file(&plist_path);
        }
        log::info!("macOS 开机自启已移除");
        Ok(())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{windows_string_restore_plan, ProxyState, RegistryValueRestore};

    #[test]
    fn windows_restore_plan_preserves_present_and_absent_values() {
        let present = ProxyState {
            enabled: false,
            server: Some("old:8080".to_string()),
            override_list: Some("localhost".to_string()),
            #[cfg(target_os = "macos")]
            macos_services: Vec::new(),
        };
        assert_eq!(
            windows_string_restore_plan(&present),
            (
                RegistryValueRestore::Set("old:8080".to_string()),
                RegistryValueRestore::Set("localhost".to_string())
            )
        );

        let absent = ProxyState::default();
        assert_eq!(
            windows_string_restore_plan(&absent),
            (RegistryValueRestore::Delete, RegistryValueRestore::Delete)
        );
    }
}
