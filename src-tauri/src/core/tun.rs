/// Helper for TUN mode permission requests and setup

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
