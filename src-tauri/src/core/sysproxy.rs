#[cfg(target_os = "windows")]
use std::io;
#[cfg(target_os = "windows")]
use winreg::enums::*;
#[cfg(target_os = "windows")]
use winreg::RegKey;

#[cfg(target_os = "windows")]
use windows_sys::Win32::Networking::WinInet::{
    InternetSetOptionW, INTERNET_OPTION_SETTINGS_CHANGED, INTERNET_OPTION_REFRESH,
};

/// Broadcast a system-wide setting refresh to allow browsers to pick up proxy settings immediately
fn broadcast_settings_change() {
    #[cfg(target_os = "windows")]
    unsafe {
        // Broadcast change
        InternetSetOptionW(std::ptr::null_mut(), INTERNET_OPTION_SETTINGS_CHANGED, std::ptr::null_mut(), 0);
        // Refresh 
        InternetSetOptionW(std::ptr::null_mut(), INTERNET_OPTION_REFRESH, std::ptr::null_mut(), 0);
    }
}

/// Enable Windows HTTP/SOCKS system proxy
pub fn enable_system_proxy(server: &str, bypass: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu.open_subkey_with_flags(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings",
            KEY_SET_VALUE,
        ).map_err(|e| e.to_string())?;

        key.set_value("ProxyEnable", &1u32).map_err(|e| e.to_string())?;
        key.set_value("ProxyServer", &server).map_err(|e| e.to_string())?;
        if !bypass.is_empty() {
            key.set_value("ProxyOverride", &bypass).map_err(|e| e.to_string())?;
        }

        broadcast_settings_change();
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        // NOOP for non-windows
        Ok(())
    }
}

/// Disable Windows HTTP/SOCKS system proxy
pub fn disable_system_proxy() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = hkcu.open_subkey_with_flags(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings",
            KEY_SET_VALUE,
        ).map_err(|e| e.to_string())?;

        key.set_value("ProxyEnable", &0u32).map_err(|e| e.to_string())?;

        broadcast_settings_change();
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
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            KEY_SET_VALUE,
        ).map_err(|e| e.to_string())?;
        
        let command = format!("\"{}\"", app_path);
        
        key.set_value("myProxy", &command).map_err(|e| e.to_string())?;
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
            "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
            KEY_SET_VALUE | KEY_QUERY_VALUE,
        ).map_err(|e| e.to_string())?;
        
        let _ = key.delete_value("myProxy");
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(())
    }
}

