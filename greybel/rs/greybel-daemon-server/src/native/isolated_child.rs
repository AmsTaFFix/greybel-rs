#![allow(unsafe_code)]

//! `std::process::Command` lets a child inherit every inheritable handle of this process, such as the second copy of
//! a launcher's output pipe that `cargo run` and other Rust programs pass to their children; while a daemon has one
//! open, the launcher's reader waits until the daemon exits.

use std::ffi::{OsStr, OsString, c_void};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::ExitStatusExt;
use std::path::Path;
use std::process::ExitStatus;
use std::sync::Arc;
use std::time::Duration;
use std::{io, ptr};

use windows_sys::Win32::Foundation::{
    HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList,
    LPPROC_THREAD_ATTRIBUTE_LIST, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION,
    STARTF_USESTDHANDLES, STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute,
    WaitForSingleObject,
};

pub struct IsolatedChild {
    process: Arc<OwnedHandle>,
    pid: u32,
}

impl IsolatedChild {
    pub fn spawn(
        program: &Path,
        arguments: &[OsString],
        streams: &[OwnedHandle; 3],
        creation_flags: u32,
    ) -> io::Result<Self> {
        let mut handles = streams
            .each_ref()
            .map(|stream| stream.as_raw_handle() as HANDLE);

        for handle in handles {
            // SAFETY: the handle is open; the flag only changes what children inherit.
            if unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) }
                == 0
            {
                return Err(io::Error::last_os_error());
            }
        }

        let attributes = AttributeList::new()?;

        attributes.set_handle_list(&mut handles)?;

        // SAFETY: an all-zero STARTUPINFOEXW is valid.
        let mut startup: STARTUPINFOEXW = unsafe { std::mem::zeroed() };

        startup.StartupInfo.cb = u32::try_from(size_of::<STARTUPINFOEXW>()).unwrap_or(u32::MAX);
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        [
            startup.StartupInfo.hStdInput,
            startup.StartupInfo.hStdOutput,
            startup.StartupInfo.hStdError,
        ] = handles;
        startup.lpAttributeList = attributes.list;

        let application = Self::wide(program.as_os_str());
        let mut command_line = Self::create_command_line(program, arguments);
        // SAFETY: an all-zero PROCESS_INFORMATION is valid.
        let mut information: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: every pointer is valid for the call; the attribute list and the handles outlive it.
        let status = unsafe {
            CreateProcessW(
                application.as_ptr(),
                command_line.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                1,
                creation_flags | EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                ptr::null(),
                ptr::null(),
                &raw const startup.StartupInfo,
                &raw mut information,
            )
        };

        if status == 0 {
            return Err(io::Error::last_os_error());
        }

        // SAFETY: CreateProcessW returned these handles for us to close.
        let (process, _thread) = unsafe {
            (
                OwnedHandle::from_raw_handle(information.hProcess),
                OwnedHandle::from_raw_handle(information.hThread),
            )
        };

        Ok(Self {
            process: Arc::new(process),
            pid: information.dwProcessId,
        })
    }

    pub const fn id(&self) -> u32 {
        self.pid
    }

    pub async fn wait(&self, limit: Duration) -> Option<ExitStatus> {
        let process = Arc::clone(&self.process);
        let milliseconds = u32::try_from(limit.as_millis()).unwrap_or(INFINITE - 1);

        tokio::task::spawn_blocking(move || Self::read_exit(&process, milliseconds))
            .await
            .ok()
            .flatten()
    }

    pub fn try_wait(&self) -> Option<ExitStatus> {
        Self::read_exit(&self.process, 0)
    }

    pub fn kill(&self) {
        // SAFETY: the process handle is open.
        unsafe { TerminateProcess(self.process.as_raw_handle() as HANDLE, 1) };
    }

    fn read_exit(process: &OwnedHandle, milliseconds: u32) -> Option<ExitStatus> {
        let handle = process.as_raw_handle() as HANDLE;
        let mut code = 0;

        // SAFETY: the process handle is open.
        unsafe {
            (WaitForSingleObject(handle, milliseconds) == WAIT_OBJECT_0
                && GetExitCodeProcess(handle, &raw mut code) != 0)
                .then(|| ExitStatus::from_raw(code))
        }
    }

    fn wide(text: &OsStr) -> Vec<u16> {
        text.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn create_command_line(program: &Path, arguments: &[OsString]) -> Vec<u16> {
        let mut line = Vec::new();

        for (index, argument) in std::iter::once(program.as_os_str())
            .chain(arguments.iter().map(OsString::as_os_str))
            .enumerate()
        {
            if index > 0 {
                line.push(u16::from(b' '));
            }

            Self::quote(argument, &mut line);
        }

        line.push(0);

        line
    }

    /// C runtime command-line quoting: empty arguments and arguments with spaces, tabs or quotes require quotes, and
    /// backslashes before quotes are doubled.
    fn quote(argument: &OsStr, line: &mut Vec<u16>) {
        let backslash = u16::from(b'\\');
        let quote = u16::from(b'"');
        let mut backslashes = 0;

        if !argument.is_empty()
            && !argument
                .encode_wide()
                .any(|character| [u16::from(b' '), u16::from(b'\t'), quote].contains(&character))
        {
            line.extend(argument.encode_wide());

            return;
        }

        line.push(quote);

        for character in argument.encode_wide() {
            if character == backslash {
                backslashes += 1;
                continue;
            }

            let count = if character == quote {
                backslashes * 2 + 1
            } else {
                backslashes
            };

            line.extend(std::iter::repeat_n(backslash, count));
            line.push(character);
            backslashes = 0;
        }

        line.extend(std::iter::repeat_n(backslash, backslashes * 2));
        line.push(quote);
    }
}

struct AttributeList {
    list: LPPROC_THREAD_ATTRIBUTE_LIST,
    _buffer: Vec<usize>,
}

impl AttributeList {
    fn new() -> io::Result<Self> {
        let mut size = 0;

        // SAFETY: the first call only reports the size; the buffer is aligned and of that size.
        unsafe {
            InitializeProcThreadAttributeList(ptr::null_mut(), 1, 0, &raw mut size);

            let mut buffer = vec![0_usize; size.div_ceil(size_of::<usize>())];
            let list = buffer.as_mut_ptr().cast();

            if InitializeProcThreadAttributeList(list, 1, 0, &raw mut size) == 0 {
                return Err(io::Error::last_os_error());
            }

            Ok(Self {
                list,
                _buffer: buffer,
            })
        }
    }

    /// `handles` must outlive the process creation.
    fn set_handle_list(&self, handles: &mut [HANDLE; 3]) -> io::Result<()> {
        // SAFETY: the list is initialized and the value points to the handles.
        let status = unsafe {
            UpdateProcThreadAttribute(
                self.list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                handles.as_mut_ptr().cast::<c_void>(),
                size_of_val(handles),
                ptr::null_mut(),
                ptr::null(),
            )
        };

        if status == 0 {
            return Err(io::Error::last_os_error());
        }

        Ok(())
    }
}

impl Drop for AttributeList {
    fn drop(&mut self) {
        // SAFETY: the list was initialized.
        unsafe { DeleteProcThreadAttributeList(self.list) };
    }
}
