#![allow(unsafe_code)]

mod attribute_list;
mod pipe;
mod profile;
mod win32;

use std::collections::BTreeMap;
use std::ffi::{OsStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::ExitStatusExt;
use std::path::Path;
use std::process::ExitStatus;
use std::sync::Arc;
use std::{io, ptr};

use attribute_list::AttributeList;
use duplex_client_driver_worker::process::{
    Child, ClientProcess, ExitFuture, PreparedProcess, StderrMode,
};
use duplex_transport::TransportOptions;
use pipe::Pipe;
use profile::Profile;
use tokio::sync::watch;
use win32::{quote, struct_size, wide};
use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::Security::SECURITY_CAPABILITIES;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
    EXTENDED_STARTUPINFO_PRESENT, GetExitCodeProcess, GetProcessId, INFINITE,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
    PROCESS_INFORMATION, ResumeThread, STARTF_USESTDHANDLES, STARTUPINFOEXW, WaitForSingleObject,
};

use super::environment::RendererEnvironment;
use crate::protocol::BridgeDriver;

/// Closing the job object's last handle ends its processes.
pub struct AppContainerChild {
    job: OwnedHandle,
    exit: watch::Receiver<Option<u32>>,
    id: u32,
}

impl AppContainerChild {
    const PROFILE_DESCRIPTION: &str = "Grey Hack browser renderer";
    const PROFILE_NAME: &str = "greyhack-browser-renderer";

    /// # Panics
    ///
    /// Outside a `LocalSet`.
    pub fn spawn(
        executable: &Path,
        arguments: &[&OsStr],
        readable: &[&Path],
        stderr: StderrMode,
    ) -> io::Result<PreparedProcess<BridgeDriver>> {
        let Some(folder) = readable.first() else {
            return Err(io::Error::other("the renderer needs a readable folder"));
        };
        let profile = Profile::open()?;

        for folder in readable {
            profile.grant_read(folder)?;
        }

        let temporary = profile.folder()?.join("Temp");
        let (stdin_server, stdin_client) = Pipe::create_to_child()?;
        let (stdout_server, stdout_client) = Pipe::create_from_child()?;
        let (stderr_server, stderr_client) = Pipe::create_from_child()?;
        let (process, job) = Self::create_process(
            &profile,
            executable,
            arguments,
            folder,
            &temporary,
            [&stdin_client, &stdout_client, &stderr_client],
        )?;

        drop((stdin_client, stdout_client, stderr_client));

        // SAFETY: the process handle is valid.
        let id = unsafe { GetProcessId(process.as_raw_handle() as HANDLE) };
        let process = Arc::new(process);
        let (exit_sender, exit) = watch::channel(None);

        std::thread::Builder::new()
            .name("greyhack-browser renderer exit".to_owned())
            .spawn(move || {
                // SAFETY: the process handle lives as long as this thread has it.
                let code = unsafe {
                    let handle = process.as_raw_handle() as HANDLE;
                    let mut code = 1;

                    if WaitForSingleObject(handle, INFINITE) == WAIT_OBJECT_0 {
                        GetExitCodeProcess(handle, &raw mut code);
                    }

                    code
                };

                let _ = exit_sender.send(Some(code));
            })?;

        Ok(PreparedProcess::adopt(
            ClientProcess,
            Self { job, exit, id },
            stdout_server,
            stdin_server,
            Some(Box::new(stderr_server)),
            stderr,
            TransportOptions::default(),
        ))
    }

    fn create_process(
        profile: &Profile,
        executable: &Path,
        arguments: &[&OsStr],
        folder: &Path,
        temporary: &Path,
        streams: [&OwnedHandle; 3],
    ) -> io::Result<(OwnedHandle, OwnedHandle)> {
        let attributes = AttributeList::new(2)?;
        let mut capabilities = SECURITY_CAPABILITIES {
            AppContainerSid: profile.sid,
            Capabilities: ptr::null_mut(),
            CapabilityCount: 0,
            Reserved: 0,
        };
        let mut handles = streams.map(|stream| stream.as_raw_handle() as HANDLE);

        attributes.update(
            PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
            (&raw mut capabilities).cast(),
            size_of::<SECURITY_CAPABILITIES>(),
        )?;
        attributes.update(
            PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
            handles.as_mut_ptr().cast(),
            size_of_val(&handles),
        )?;

        // SAFETY: an all-zero STARTUPINFOEXW is valid.
        let mut startup: STARTUPINFOEXW = unsafe { std::mem::zeroed() };

        startup.StartupInfo.cb = struct_size::<STARTUPINFOEXW>();
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        [
            startup.StartupInfo.hStdInput,
            startup.StartupInfo.hStdOutput,
            startup.StartupInfo.hStdError,
        ] = handles;
        startup.lpAttributeList = attributes.list;

        let application = wide(executable.as_os_str());
        let command_line = std::iter::once(executable.as_os_str())
            .chain(arguments.iter().copied())
            .map(quote)
            .collect::<Vec<_>>()
            .join(" ");
        let mut command_line = wide(OsStr::new(&command_line));
        let environment = Self::environment(temporary);
        let current_folder = wide(folder.as_os_str());
        // SAFETY: an all-zero PROCESS_INFORMATION is valid.
        let mut information: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

        // SAFETY: every pointer is valid for the call; the attribute list and its values outlive it.
        let status = unsafe {
            CreateProcessW(
                application.as_ptr(),
                command_line.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                1,
                EXTENDED_STARTUPINFO_PRESENT
                    | CREATE_SUSPENDED
                    | CREATE_NO_WINDOW
                    | CREATE_UNICODE_ENVIRONMENT,
                environment.as_ptr().cast(),
                current_folder.as_ptr(),
                &raw const startup.StartupInfo,
                &raw mut information,
            )
        };

        if status == 0 {
            return Err(io::Error::last_os_error());
        }

        // SAFETY: CreateProcessW returned these handles for us to close.
        let (process, thread) = unsafe {
            (
                OwnedHandle::from_raw_handle(information.hProcess),
                OwnedHandle::from_raw_handle(information.hThread),
            )
        };
        let job = Self::create_job(&process);

        if job.is_ok() {
            // SAFETY: the thread handle is valid.
            unsafe { ResumeThread(thread.as_raw_handle() as HANDLE) };
        } else {
            // SAFETY: the process handle is valid; the suspended process never ran.
            unsafe {
                windows_sys::Win32::System::Threading::TerminateProcess(
                    process.as_raw_handle() as HANDLE,
                    1,
                )
            };
        }

        Ok((process, job?))
    }

    fn create_job(process: &OwnedHandle) -> io::Result<OwnedHandle> {
        // SAFETY: the job handle is checked before it is owned; the limits are a valid structure of their size.
        unsafe {
            let job = CreateJobObjectW(ptr::null(), ptr::null());

            if job.is_null() {
                return Err(io::Error::last_os_error());
            }

            let job = OwnedHandle::from_raw_handle(job);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();

            limits.BasicLimitInformation.LimitFlags =
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
            limits.BasicLimitInformation.ActiveProcessLimit = 1;

            let status = SetInformationJobObject(
                job.as_raw_handle() as HANDLE,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast::<c_void>(),
                struct_size::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>(),
            );

            if status == 0
                || AssignProcessToJobObject(
                    job.as_raw_handle() as HANDLE,
                    process.as_raw_handle() as HANDLE,
                ) == 0
            {
                return Err(io::Error::last_os_error());
            }

            Ok(job)
        }
    }

    fn environment(temporary: &Path) -> Vec<u16> {
        let mut variables = RendererEnvironment::variables()
            .into_iter()
            .map(|(name, value)| (name.to_string_lossy().to_uppercase(), (name, value)))
            .collect::<BTreeMap<_, _>>();

        for name in ["TEMP", "TMP"] {
            variables.insert(
                name.to_owned(),
                (name.into(), temporary.as_os_str().to_owned()),
            );
        }

        let mut block = Vec::new();

        for (name, value) in variables.into_values() {
            block.extend(name.encode_wide());
            block.push(u16::from(b'='));
            block.extend(value.encode_wide());
            block.push(0);
        }

        block.push(0);

        block
    }
}

impl Child for AppContainerChild {
    fn id(&self) -> Option<u32> {
        Some(self.id)
    }

    fn wait(&mut self) -> ExitFuture<'_> {
        Box::pin(async move {
            let code = self
                .exit
                .wait_for(Option::is_some)
                .await
                .map_err(|_| io::Error::other("the renderer's exit is unknown"))?
                .unwrap_or(1);

            Ok(Some(ExitStatus::from_raw(code)))
        })
    }

    fn start_kill(&mut self) -> io::Result<()> {
        // SAFETY: the job handle is valid.
        if unsafe { TerminateJobObject(self.job.as_raw_handle() as HANDLE, 1) } == 0 {
            return Err(io::Error::last_os_error());
        }

        Ok(())
    }
}
