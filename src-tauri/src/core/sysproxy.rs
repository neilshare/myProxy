#[cfg(target_os = "windows")]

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
#[derive(Debug, Clone)]
pub struct ProxyState {
    pub enabled: bool,
    pub server: Option<String>,
    pub override_list: Option<String>,
}

impl Default for ProxyState {
    fn default() -> Self {
        Self {
            enabled: false,
            server: None,
            override_list: None,
        }
    }
}

// static mut SAVED_PROXY_STATE: Option<ProxyState> = None;

/// Broadcast a system-wide setting refresh to allow browsers to pick up proxy settings immediately
fn broadcast_settings_change() {
    #[cfg(target_os = "windows")]
    unsafe {
        // 1. Use WinINet API to notify
        InternetSetOptionW(std::ptr::null_mut(), INTERNET_OPTION_SETTINGS_CHANGED, std::ptr::null_mut(), 0);
        InternetSetOptionW(std::ptr::null_mut(), INTERNET_OPTION_REFRESH, std::ptr::null_mut(), 0);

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
            Err(e) => Err(format!("缺少修改系统代理的权限: {}", e))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}

/// Save the current system proxy state
pub fn save_proxy_state() -> Result<ProxyState, String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu.open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            KEY_READ,
        ).map_err(|e| format!("无法读取代理设置: {}", e))?;

        let enabled: u32 = key.get_value::<u32, _>("ProxyEnable")
            .unwrap_or(0u32);
        let server: Option<String> = key.get_value::<String, _>("ProxyServer").ok();
        let override_list: Option<String> = key.get_value::<String, _>("ProxyOverride").ok();

        Ok(ProxyState {
            enabled: enabled == 1,
            server,
            override_list,
        })
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(ProxyState::default())
    }
}

/// Restore the saved system proxy state
pub fn restore_proxy_state(state: Option<ProxyState>) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if let Some(state) = state {
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let key = hkcu.open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
                KEY_WRITE | KEY_QUERY_VALUE,
            ).map_err(|e| format!("无法打开注册表键: {}", e))?;

            if state.enabled {
                if let Some(server) = &state.server {
                    key.set_value("ProxyEnable", &1u32)
                        .map_err(|e| format!("无法设置ProxyEnable: {}", e))?;
                    key.set_value("ProxyServer", server)
                        .map_err(|e| format!("无法设置ProxyServer: {}", e))?;
                }
                if let Some(override_list) = &state.override_list {
                    key.set_value("ProxyOverride", override_list)
                        .map_err(|e| format!("无法设置ProxyOverride: {}", e))?;
                }
            } else {
                key.set_value("ProxyEnable", &0u32)
                    .map_err(|e| format!("无法设置ProxyEnable: {}", e))?;
            }

            broadcast_settings_change();
            log::info!("已恢复原始系统代理设置");
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}

/// Verify that system proxy settings are correctly applied
pub fn verify_system_proxy(expected_server: &str, expected_enabled: bool) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu.open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            KEY_READ,
        ).map_err(|e| format!("无法读取代理设置进行验证: {}", e))?;

        let enabled: u32 = key.get_value::<u32, _>("ProxyEnable")
            .map_err(|e| format!("无法读取ProxyEnable: {}", e))?;
        let server: Option<String> = key.get_value::<String, _>("ProxyServer").ok();

        let is_enabled = enabled == 1;
        
        // Match logic that handles both "ip:port" and "http=ip:port;https=ip:port"
        let server_match = match (server, expected_server) {
            (Some(s), expected) if !expected.is_empty() => {
                let s_lower = s.to_lowercase();
                let exp_lower = expected.to_lowercase();
                s_lower == exp_lower || exp_lower.contains(&s_lower) || s_lower.contains(&exp_lower)
            },
            (None, expected) => expected.is_empty(),
            (Some(s), expected) if expected.is_empty() => s.trim().is_empty(),
            _ => false,
        };

        let registry_match = is_enabled == expected_enabled && server_match;

        // If it should be enabled, also verify we can actually connect to the local proxy listener
        if registry_match && expected_enabled && !expected_server.is_empty() {
            // Extract IP:Port from possible "http=127.0.0.1:7890;..."
            let target = if expected_server.contains('=') {
                expected_server.split(';')
                    .find(|part| part.starts_with("http="))
                    .and_then(|part| part.split('=').nth(1))
                    .unwrap_or(expected_server)
            } else {
                expected_server
            };

            // Test TCP connection to the proxy port
            match std::net::TcpStream::connect_timeout(
                &target.parse().map_err(|_| format!("Invalid proxy address format: {}", target))?,
                std::time::Duration::from_secs(2)  // 增加超时时间到2秒
            ) {
                Ok(_) => {
                    log::info!("Proxy connection test successful for {}", target);
                    Ok(true)
                },
                Err(e) => {
                    log::warn!("Proxy connection test failed for {}: {}", target, e);
                    Ok(false)
                }
            }
        } else {
            Ok(registry_match)
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(true)
    }
}

pub fn enable_system_proxy(server: &str, bypass: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        // Note: The caller should save the state if needed before calling this.

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu.open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            KEY_WRITE | KEY_QUERY_VALUE,
        ).map_err(|e| format!("Failed to open registry key: {}", e))?;

        key.set_value("ProxyEnable", &1u32).map_err(|e| format!("Failed to set ProxyEnable: {}", e))?;
        key.set_value("ProxyServer", &server).map_err(|e| format!("Failed to set ProxyServer: {}", e))?;
        if !bypass.is_empty() {
            key.set_value("ProxyOverride", &bypass).map_err(|e| format!("Failed to set ProxyOverride: {}", e))?;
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
                    log::warn!("Proxy verification failed, retrying ({}/{})", attempt, max_retries);
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
                Err(e) => {
                    return Err(format!("验证系统代理时出错: {}", e));
                }
            }
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}

pub fn disable_system_proxy() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu.open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            KEY_WRITE | KEY_QUERY_VALUE,
        ).map_err(|e| format!("Failed to open registry key: {}", e))?;

        key.set_value("ProxyEnable", &0u32).map_err(|e| format!("Failed to set ProxyEnable: {}", e))?;
        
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
                    log::warn!("Proxy disable verification failed, retrying ({}/{})", attempt, max_retries);
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
                Err(e) => {
                    return Err(format!("验证系统代理禁用时出错: {}", e));
                }
            }
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}

/// Set auto-start on Windows boot
pub fn enable_auto_start(app_path: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu.open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            KEY_WRITE,
        ).map_err(|e| format!("无法打开开机启动项: {}", e))?;
 
        let command = format!("\"{}\"", app_path);

        key.set_value("myProxy", &command).map_err(|e| e.to_string())?;
        log::info!("已设置开机自启动: {}", app_path);
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}

/// Remove auto-start from Windows boot
pub fn disable_auto_start() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu.open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            KEY_SET_VALUE | KEY_QUERY_VALUE,
        ).map_err(|e| e.to_string())?;

        let _ = key.delete_value("myProxy");
        log::info!("已移除开机自启动");
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}
