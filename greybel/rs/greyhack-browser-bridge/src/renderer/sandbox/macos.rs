#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char};
use std::path::Path;

use super::SandboxError;

unsafe extern "C" {
    fn sandbox_init(profile: *const c_char, flags: u64, error: *mut *mut c_char) -> i32;
    fn sandbox_free_error(error: *mut c_char);
}

/// A Seatbelt profile: everything not allowed is denied, including every network operation.
const PROFILE: &str = r#"(version 1)
(deny default)
(allow file-read*
    (subpath "/System")
    (subpath "/Library/Fonts")
    (subpath "/usr/lib")
    (subpath "/usr/share")
    (subpath "/private/var/db/timezone")
    (literal "/dev/null")
    (literal "/dev/random")
    (literal "/dev/urandom")
    (subpath (param "FOLDER")))
(allow file-read-metadata)
(allow file-map-executable (subpath (param "FOLDER")) (subpath "/System") (subpath "/usr/lib"))
(allow file-read* file-write* (subpath (param "CACHE")))
(allow mach-lookup (global-name "com.apple.fonts") (global-name "com.apple.FontObjectsServer"))
(allow sysctl-read)
"#;

pub fn enter(folder: &Path, cache: &Path) -> Result<(), SandboxError> {
    let folder = canonical(folder)?;
    let cache = canonical(cache)?;
    let profile = PROFILE
        .replace(r#"(param "FOLDER")"#, &quote(&folder))
        .replace(r#"(param "CACHE")"#, &quote(&cache));
    let profile =
        CString::new(profile).map_err(|error| SandboxError::Refusal(error.to_string()))?;
    let mut error = std::ptr::null_mut();

    // SAFETY: the profile is a NUL-terminated string; a returned error is freed after it is copied.
    unsafe {
        if sandbox_init(profile.as_ptr(), 0, &raw mut error) == 0 {
            return Ok(());
        }

        let message = if error.is_null() {
            "sandbox_init failed".to_owned()
        } else {
            let message = CStr::from_ptr(error).to_string_lossy().into_owned();

            sandbox_free_error(error);

            message
        };

        Err(SandboxError::Refusal(message))
    }
}

fn canonical(path: &Path) -> Result<String, SandboxError> {
    let path = std::fs::canonicalize(path)
        .map_err(|error| SandboxError::Refusal(format!("{}: {error}", path.display())))?;

    path.into_os_string()
        .into_string()
        .map_err(|path| SandboxError::Refusal(format!("{} is not UTF-8", path.to_string_lossy())))
}

fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}
