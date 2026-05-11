//! Helper for TUN mode permission requests and setup

#[cfg(target_os = "windows")]
pub fn check_admin() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token_handle: HANDLE = INVALID_HANDLE_VALUE;
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token_handle) == 0 {
            log::error!("Failed to open process token");
            return false;
        }

        let mut elevation = 0u32;
        let mut size = std::mem::size_of::<u32>() as u32;

        let result = GetTokenInformation(
            token_handle,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            size,
            &mut size,
        );

        CloseHandle(token_handle);

        if result == 0 {
            log::error!("Failed to get elevation information");
            return false;
        }

        elevation != 0
    }
}

#[cfg(target_os = "macos")]
pub fn check_admin() -> bool {
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn check_admin() -> bool {
    // Linux and other Unix-like: check if running as root
    unsafe { libc::geteuid() == 0 }
}

#[cfg(target_os = "windows")]
pub fn request_admin() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    const ERROR_CANCELLED: i32 = 1223;

    let current_exe =
        std::env::current_exe().map_err(|e| format!("Failed to get current executable: {}", e))?;

    let script = format!(
        "Start-Process -FilePath '{}' -ArgumentList 'run', '-c', '\"{}\"' -Verb RunAs -WindowStyle Hidden",
        current_exe.display(),
        std::env::args().nth(1).unwrap_or_default()
    );

    log::info!("Requesting administrator privileges...");

    match Command::new("powershell")
        .arg("-Command")
        .arg(&script)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    {
        Ok(_) => {
            log::info!("Admin privilege request sent");
            std::process::exit(0);
        }
        Err(e) => {
            if let Some(raw_os_error) = e.raw_os_error() {
                if raw_os_error == ERROR_CANCELLED {
                    log::warn!("User cancelled admin privilege request");
                    return Err("用户取消了管理员权限请求".to_string());
                }
            }
            let err_msg = format!("Failed to request admin privileges: {}", e);
            log::error!("{}", err_msg);
            Err(err_msg)
        }
    }
}

#[cfg(target_os = "macos")]
pub fn request_admin() -> Result<(), String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Failed to get current executable: {}", e))?;

    log::info!("Requesting root privileges via osascript (macOS)...");

    // Use osascript to display the native macOS authentication dialog
    let script = format!(
        r#"do shell script "open '{}'" with administrator privileges"#,
        current_exe.display()
    );

    match std::process::Command::new("osascript")
        .arg("-e")
        .arg(&script)
        .spawn()
    {
        Ok(_) => {
            log::info!("Root privilege request sent via osascript");
            std::process::exit(0);
        }
        Err(e) => {
            let err_msg = format!(
                "无法通过 osascript 请求 root 权限: {}。\n\
                 请尝试在终端中以 sudo 运行应用。",
                e
            );
            log::error!("{}", err_msg);
            Err(err_msg)
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn request_admin() -> Result<(), String> {
    // Linux: Use pkexec to re-launch with root privileges for TUN mode
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Failed to get current executable: {}", e))?;

    log::info!("Requesting root privileges via pkexec...");

    match std::process::Command::new("pkexec")
        .arg(current_exe)
        .spawn()
    {
        Ok(_) => {
            log::info!("Root privilege request sent via pkexec");
            std::process::exit(0);
        }
        Err(e) => {
            let err_msg = format!(
                "Failed to request root privileges: {}. Ensure pkexec (polkit) is installed.",
                e
            );
            log::error!("{}", err_msg);
            Err(err_msg)
        }
    }
}
