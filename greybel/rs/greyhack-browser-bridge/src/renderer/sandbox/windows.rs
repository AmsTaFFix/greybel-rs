#![allow(unsafe_code)]

use std::ffi::c_void;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TokenIsAppContainer};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

use super::SandboxError;

/// The bridge starts the renderer in an AppContainer; the renderer only checks that it is in one.
pub fn enter() -> Result<(), SandboxError> {
    // SAFETY: the token handle is closed after the query, which writes a u32.
    let in_app_container = unsafe {
        let mut token: HANDLE = std::ptr::null_mut();

        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) == 0 {
            return Err(SandboxError::Refusal(
                std::io::Error::last_os_error().to_string(),
            ));
        }

        let mut value = 0_u32;
        let mut length = 0;
        let status = GetTokenInformation(
            token,
            TokenIsAppContainer,
            (&raw mut value).cast::<c_void>(),
            u32::BITS / 8,
            &raw mut length,
        );

        CloseHandle(token);

        status != 0 && value != 0
    };

    if in_app_container {
        Ok(())
    } else {
        Err(SandboxError::NoAppContainer)
    }
}
