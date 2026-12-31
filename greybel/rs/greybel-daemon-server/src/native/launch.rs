use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::{Duration, Instant};

use tokio::time::timeout;

use super::block::ProgramBlock;
#[cfg(windows)]
use super::isolated_child::IsolatedChild;
use crate::DaemonAccess;

#[derive(Clone, Debug)]
pub struct DaemonProcess {
    program: PathBuf,
    arguments: Vec<OsString>,
    idle_timeout: Duration,
}

struct Start {
    line: String,
    status: Option<ExitStatus>,
    pid: Option<u32>,
    is_unresponsive: bool,
}

#[derive(Debug)]
pub struct DaemonLaunch {
    pub log: PathBuf,
    pub pid: Option<u32>,
    pub port: Option<u16>,
    pub block: Option<ProgramBlock>,
    /// The daemon didn't respond within `START_TIMEOUT` and was killed.
    pub is_unresponsive: bool,
}

impl DaemonProcess {
    /// How long a daemon that closed its output without a port, or was killed, gets to end.
    const EXIT_TIMEOUT: Duration = Duration::from_secs(1);
    pub const START_TIMEOUT: Duration = Duration::from_secs(30);

    #[must_use]
    pub fn new(
        program: impl Into<PathBuf>,
        arguments: impl IntoIterator<Item = impl Into<OsString>>,
        idle_timeout: Duration,
    ) -> Self {
        Self {
            program: program.into(),
            arguments: arguments.into_iter().map(Into::into).collect(),
            idle_timeout,
        }
    }

    #[must_use]
    pub fn program(&self) -> &std::path::Path {
        &self.program
    }

    pub async fn start(&self, access: &DaemonAccess) -> std::io::Result<DaemonLaunch> {
        let log = access.log_path();
        let mut arguments = self.arguments.clone();

        arguments.extend([
            "--port".into(),
            access.port.to_string().into(),
            "--token-file".into(),
            access.token_file.clone().into_os_string(),
            "--idle-timeout".into(),
            self.idle_timeout.as_secs().to_string().into(),
        ]);

        let start = Instant::now();
        let Start {
            line,
            status,
            pid,
            is_unresponsive,
        } = self.launch(&log, &arguments).await?;
        let port = line.trim().parse().ok();
        let block = match status {
            _ if is_unresponsive => {
                ProgramBlock::from_unresponsiveness(&self.program, Self::START_TIMEOUT)
            }
            Some(status) => ProgramBlock::from_exit(&self.program, status, start.elapsed()),
            None if port.is_none() => {
                ProgramBlock::from_unresponsiveness(&self.program, Self::START_TIMEOUT)
            }
            None => None,
        };

        Ok(DaemonLaunch {
            log,
            pid: (status.is_none() && !is_unresponsive)
                .then_some(pid)
                .flatten(),
            port,
            block,
            is_unresponsive,
        })
    }

    #[cfg(not(windows))]
    async fn launch(&self, log: &Path, arguments: &[OsString]) -> std::io::Result<Start> {
        use std::process::Stdio;

        use tokio::io::{AsyncBufReadExt, BufReader};

        let stderr = std::fs::File::create(log).map_or_else(|_| Stdio::null(), Stdio::from);
        let mut command = tokio::process::Command::new(&self.program);

        command
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(stderr);
        #[cfg(unix)]
        command.process_group(0);

        let mut daemon = command.spawn()?;
        let mut line = String::new();
        let mut has_output_end = false;
        let mut has_start_timeout = false;

        if let Some(stdout) = daemon.stdout.take() {
            match timeout(
                Self::START_TIMEOUT,
                BufReader::new(stdout).read_line(&mut line),
            )
            .await
            {
                Ok(Ok(0) | Err(_)) => has_output_end = true,
                Ok(Ok(_)) => {}
                Err(_) => has_start_timeout = true,
            }
        }

        let status = if has_output_end {
            timeout(Self::EXIT_TIMEOUT, daemon.wait())
                .await
                .ok()
                .and_then(Result::ok)
        } else {
            daemon.try_wait().ok().flatten()
        };
        let is_unresponsive = has_start_timeout && status.is_none();

        if is_unresponsive {
            // A process that hangs in the kernel ignores even SIGKILL.
            let _ = daemon.start_kill();
            let _ = timeout(Self::EXIT_TIMEOUT, daemon.wait()).await;
        }

        Ok(Start {
            line,
            status,
            pid: daemon.id(),
            is_unresponsive,
        })
    }

    #[cfg(windows)]
    async fn launch(&self, log: &Path, arguments: &[OsString]) -> std::io::Result<Start> {
        use std::io::BufRead;

        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let open_null = || {
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open("NUL")
        };
        let stdin = open_null()?;
        let stderr = std::fs::File::create(log).or_else(|_| open_null())?;
        let (reader, writer) = std::io::pipe()?;
        let streams = [stdin.into(), writer.into(), stderr.into()];
        let daemon = IsolatedChild::spawn(
            &self.program,
            arguments,
            &streams,
            CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW,
        )?;

        // The output ends when the daemon closes it, once this process has no copy open.
        drop(streams);

        let (sender, receiver) = tokio::sync::oneshot::channel();

        // A thread, not a blocking task: the read waits as long as a daemon neither writes nor closes its output, and
        // the runtime's shutdown would wait for it.
        std::thread::Builder::new()
            .name("greybel daemon output".to_owned())
            .spawn(move || {
                let mut line = String::new();
                let result = std::io::BufReader::new(reader).read_line(&mut line);

                let _ = sender.send(result.map(|_| line));
            })?;

        let (line, has_output_end, has_start_timeout) =
            match timeout(Self::START_TIMEOUT, receiver).await {
                Ok(Ok(Ok(line))) => {
                    let is_end = line.is_empty();

                    (line, is_end, false)
                }
                Ok(_) => (String::new(), true, false),
                Err(_) => (String::new(), false, true),
            };
        let status = if has_output_end {
            daemon.wait(Self::EXIT_TIMEOUT).await
        } else {
            daemon.try_wait()
        };
        let is_unresponsive = has_start_timeout && status.is_none();

        if is_unresponsive {
            daemon.kill();
            daemon.wait(Self::EXIT_TIMEOUT).await;
        }

        Ok(Start {
            line,
            status,
            pid: Some(daemon.id()),
            is_unresponsive,
        })
    }
}
