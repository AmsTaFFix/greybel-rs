#![allow(unsafe_code)]

use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::lock::LockFile;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaemonRun {
    pub pid: u32,
    pub port: u16,
    pub toolchain: String,
    pub toolchain_folder: Option<PathBuf>,
    pub start_unix_millis: u64,
}

impl DaemonRun {
    const EXIT_TIMEOUT: Duration = Duration::from_secs(5);
    /// A daemon writes the file right after it takes the lock.
    const READ_ATTEMPTS: u32 = 20;
    const RETRY_INTERVAL: Duration = Duration::from_millis(25);

    pub fn find(lock: &LockFile) -> io::Result<Option<Self>> {
        for _ in 0..Self::READ_ATTEMPTS {
            match lock.read_owner()? {
                None => return Ok(None),
                Some(text) => {
                    if let Some(run) = Self::parse(&text) {
                        return Ok(Some(run));
                    }
                }
            }

            std::thread::sleep(Self::RETRY_INTERVAL);
        }

        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} doesn't describe its daemon", lock.path().display()),
        ))
    }

    /// Kills process `pid` only while it has the lock; `false` when it doesn't. Returns once the lock is free.
    pub fn kill(lock: &LockFile, pid: u32) -> io::Result<bool> {
        if Self::find(lock)?.is_none_or(|run| run.pid != pid) {
            return Ok(false);
        }

        Self::kill_process(pid)?;

        let deadline = Instant::now() + Self::EXIT_TIMEOUT;

        while Self::find(lock)?.is_some() {
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!(
                        "process {pid} still has {} after it was killed",
                        lock.path().display()
                    ),
                ));
            }

            std::thread::sleep(Self::RETRY_INTERVAL);
        }

        Ok(true)
    }

    #[must_use]
    pub fn to_text(&self) -> String {
        use std::fmt::Write as _;

        let mut text = format!(
            "pid {}\nport {}\ntoolchain {}\n",
            self.pid, self.port, self.toolchain
        );

        if let Some(folder) = &self.toolchain_folder {
            let _ = writeln!(text, "toolchain-folder {}", folder.display());
        }

        let _ = writeln!(text, "started {}", self.start_unix_millis);

        text
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let find = |key: &str| {
            text.lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix(' '))
        };

        Some(Self {
            pid: find("pid")?.parse().ok()?,
            port: find("port")?.parse().ok()?,
            toolchain: find("toolchain")?.to_owned(),
            toolchain_folder: find("toolchain-folder").map(PathBuf::from),
            start_unix_millis: find("started")?.parse().ok()?,
        })
    }

    #[cfg(unix)]
    fn kill_process(pid: u32) -> io::Result<()> {
        use rustix::process::{Pid, Signal, kill_process};

        let pid = i32::try_from(pid)
            .ok()
            .and_then(Pid::from_raw)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no process id"))?;

        kill_process(pid, Signal::KILL).map_err(io::Error::from)
    }

    #[cfg(windows)]
    fn kill_process(pid: u32) -> io::Result<()> {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_TERMINATE, TerminateProcess,
        };

        // SAFETY: plain call; a null handle reports the failure.
        let process = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };

        if process.is_null() {
            return Err(io::Error::last_os_error());
        }

        // SAFETY: the process handle is open until `CloseHandle`.
        let status = unsafe { TerminateProcess(process, 1) };
        let error = io::Error::last_os_error();

        // SAFETY: the handle is open.
        unsafe { CloseHandle(process) };

        if status == 0 { Err(error) } else { Ok(()) }
    }
}
