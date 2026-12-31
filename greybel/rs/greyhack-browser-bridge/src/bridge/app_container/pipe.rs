#![allow(unsafe_code)]

use std::ffi::OsStr;
use std::hash::{BuildHasher, RandomState};
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::{io, ptr};

use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, OPEN_EXISTING};

use super::win32::{struct_size, wide};

/// A named pipe whose server end the bridge reads or writes asynchronously and whose client end the renderer
/// inherits as a standard stream.
pub struct Pipe;

impl Pipe {
    pub fn create_to_child() -> io::Result<(NamedPipeServer, OwnedHandle)> {
        Self::create(true)
    }

    pub fn create_from_child() -> io::Result<(NamedPipeServer, OwnedHandle)> {
        Self::create(false)
    }

    fn create(is_to_child: bool) -> io::Result<(NamedPipeServer, OwnedHandle)> {
        let name = format!(
            r"\\.\pipe\greyhack-browser-{}-{:016x}",
            std::process::id(),
            RandomState::new().hash_one(std::time::SystemTime::now())
        );
        let server = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .access_inbound(!is_to_child)
            .access_outbound(is_to_child)
            .max_instances(1)
            .create(&name)?;
        let access = if is_to_child {
            GENERIC_READ
        } else {
            GENERIC_WRITE
        };
        let attributes = SECURITY_ATTRIBUTES {
            nLength: struct_size::<SECURITY_ATTRIBUTES>(),
            lpSecurityDescriptor: ptr::null_mut(),
            bInheritHandle: 1,
        };
        let name = wide(OsStr::new(&name));
        // SAFETY: the name is NUL-terminated and the attributes are valid.
        let client = unsafe {
            CreateFileW(
                name.as_ptr(),
                access,
                0,
                &raw const attributes,
                OPEN_EXISTING,
                0,
                ptr::null_mut(),
            )
        };

        if client == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }

        // SAFETY: CreateFileW returned a handle for us to close.
        Ok((server, unsafe { OwnedHandle::from_raw_handle(client) }))
    }
}
