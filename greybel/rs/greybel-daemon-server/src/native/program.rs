use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Args, Subcommand};
use greybel_data_manager::DataManager;
use greybel_toolchain::{Toolchain, ToolchainError, ToolchainStore};
use tokio::task::LocalSet;

use super::control::{DaemonControl, DaemonShutdown};
use super::daemon::{NativeDaemon, NativeOptions};
use super::launch::DaemonProcess;
use crate::{DAEMON_IDLE_TIMEOUT, DaemonAccess};

/// The `greybel-daemon` program: serves the machine's daemon on a loopback port, prints the port on the first output
/// line, and runs until it is stopped, updated or idle; `start` starts it in the background, and `toolchain install`
/// installs its version instead.
#[derive(Debug, Args)]
pub struct DaemonProgram {
    #[command(subcommand)]
    action: Option<DaemonAction>,
    /// Loopback port; 0 picks a free one.
    #[arg(long, value_name = "PORT", default_value_t = DaemonAccess::DEFAULT_PORT, global = true)]
    port: u16,
    /// File the daemon writes the token of its connections to [default: `greybel/daemon/<port>.token` in the user's
    /// data folder].
    #[arg(long, value_name = "FILE", global = true)]
    token_file: Option<PathBuf>,
    /// Seconds without connections and running tasks before the daemon stops; 0 never stops it.
    #[arg(long, value_name = "SECONDS", default_value_t = DAEMON_IDLE_TIMEOUT.as_secs(), global = true)]
    idle_timeout: u64,
    /// Folder of the installed versions of greybel that tasks start from [default: `greybel/toolchains` in the user's
    /// data folder].
    #[arg(long, value_name = "FOLDER", env = "GREYBEL_TOOLCHAINS", global = true)]
    toolchains: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
enum DaemonAction {
    /// Manages this program's version of greybel in the toolchain store.
    #[command(subcommand)]
    Toolchain(ToolchainAction),
    /// Starts the daemon on `--port` in the background unless one runs there, prints its process id and exits. A
    /// daemon that doesn't respond within 30 s is stopped; one that runs but doesn't respond is reported, not replaced.
    Start,
    /// Stops the daemon on `--port` with the token file `--token-file` after its tasks end; succeeds when none runs.
    Stop,
}

#[derive(Debug, Subcommand)]
enum ToolchainAction {
    /// Installs this program's version of greybel in the toolchain store from the release feed, then exits. Editors
    /// run a downloaded greybel-daemon this way and start the installed one.
    Install {
        /// Installs the programs in FOLDER instead, which must report this program's version, and replaces an
        /// installed build of it after stopping the daemons of the version that use the store; `make install-toolchain`
        /// installs a checkout's build this way.
        #[arg(long, value_name = "FOLDER")]
        from: Option<PathBuf>,
    },
}

impl DaemonProgram {
    const RETRY_INTERVAL: Duration = Duration::from_millis(100);
    const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);
    /// Milliseconds `toolchain install --from` waits between stopping daemons and replacing their programs; release
    /// builds ignore it.
    #[cfg(debug_assertions)]
    const TEST_SWAP_DELAY_VARIABLE: &str = "GREYBEL_TEST_SWAP_DELAY";

    pub fn run(self, version: &str, control: &dyn DaemonControl) -> ExitCode {
        match self.action {
            Some(DaemonAction::Toolchain(ToolchainAction::Install { from })) => {
                Self::install(self.toolchains, version, from.as_deref(), control)
            }
            Some(DaemonAction::Start) => self.start(control),
            Some(DaemonAction::Stop) => self.stop(control),
            None => self.serve(version),
        }
    }

    fn create_access(port: u16, token_file: Option<PathBuf>) -> DaemonAccess {
        let mut access = DaemonAccess::from_port(port);

        if let Some(token_file) = token_file {
            access.token_file = token_file;
        }

        access
    }

    fn start(self, control: &dyn DaemonControl) -> ExitCode {
        let access = Self::create_access(self.port, self.token_file);
        let program = match std::env::current_exe() {
            Ok(program) => program,
            Err(error) => {
                eprintln!("this program's path is unknown: {error}");

                return ExitCode::FAILURE;
            }
        };
        let arguments = self
            .toolchains
            .map(|folder| vec![OsString::from("--toolchains"), folder.into_os_string()])
            .unwrap_or_default();
        let process =
            DaemonProcess::new(program, arguments, Duration::from_secs(self.idle_timeout));

        match control.start(&access, process) {
            Ok((pid, true)) => println!(
                "The daemon on port {} started (process {pid}).",
                access.port
            ),
            Ok((pid, false)) => {
                println!("The daemon on port {} runs (process {pid}).", access.port)
            }
            Err(message) => {
                eprintln!("{message}");

                return ExitCode::FAILURE;
            }
        }

        ExitCode::SUCCESS
    }

    fn stop(self, control: &dyn DaemonControl) -> ExitCode {
        let access = Self::create_access(self.port, self.token_file);

        match control.stop(&access) {
            Ok(true) => println!("The daemon on port {} stopped.", access.port),
            Ok(false) => println!("No daemon runs on port {}.", access.port),
            Err(message) => {
                eprintln!("{message}");

                return ExitCode::FAILURE;
            }
        }

        ExitCode::SUCCESS
    }

    fn install(
        toolchains: Option<PathBuf>,
        version: &str,
        programs: Option<&Path>,
        control: &dyn DaemonControl,
    ) -> ExitCode {
        let Some(store) = NativeOptions::create_store(toolchains) else {
            eprintln!("the user's data folder is unknown; give --toolchains");

            return ExitCode::FAILURE;
        };

        println!(
            "Installing greybel {version} in {}",
            store.folder().display()
        );

        let installation = match programs {
            Some(programs) => Self::replace(&store, version, programs, control),
            None => store.find_or_install_from(version, None),
        };

        match installation {
            Ok(toolchain) => {
                println!(
                    "greybel {version} is installed in {}",
                    toolchain.folder.display()
                );

                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("{error}");

                ExitCode::FAILURE
            }
        }
    }

    /// A daemon of the version leases its folder until it ends, and Windows refuses to rename the folder of a running
    /// program until its process ends. The start locks of the daemons it stops are released after the swap, so a client
    /// that starts one of them again meanwhile starts the replaced programs.
    fn replace(
        store: &ToolchainStore,
        version: &str,
        programs: &Path,
        control: &dyn DaemonControl,
    ) -> Result<Toolchain, ToolchainError> {
        let result = store.replace_programs(version, programs);

        if !matches!(result, Err(ToolchainError::InUse { .. })) {
            return result;
        }

        let shutdowns = control.stop_version(
            &DataManager::locate_or_temporary().daemon_folder(),
            version,
            store.folder(),
        );

        if shutdowns.is_empty() {
            return result;
        }

        for daemon in &shutdowns {
            println!(
                "Stopped the daemon on port {}, which ran greybel {version}",
                daemon.port
            );
        }

        Self::delay_swap_for_test();

        let result = Self::retry_replace(store, version, programs);

        for DaemonShutdown { start_lock, .. } in shutdowns {
            if let Some(start_lock) = start_lock {
                let _ = start_lock.remove();
            }
        }

        result
    }

    fn delay_swap_for_test() {
        #[cfg(debug_assertions)]
        if let Some(delay) = std::env::var(Self::TEST_SWAP_DELAY_VARIABLE)
            .ok()
            .and_then(|value| value.parse().ok())
        {
            std::thread::sleep(Duration::from_millis(delay));
        }
    }

    fn retry_replace(
        store: &ToolchainStore,
        version: &str,
        programs: &Path,
    ) -> Result<Toolchain, ToolchainError> {
        let deadline = Instant::now() + Self::SHUTDOWN_TIMEOUT;

        loop {
            let result = store.replace_programs(version, programs);
            let can_retry = matches!(&result, Err(ToolchainError::InUse { .. }))
                || (cfg!(windows) && matches!(&result, Err(ToolchainError::Io { .. })));

            if !can_retry || Instant::now() >= deadline {
                return result;
            }

            std::thread::sleep(Self::RETRY_INTERVAL);
        }
    }

    fn serve(self, version: &str) -> ExitCode {
        let access = Self::create_access(self.port, self.token_file);
        let options = NativeOptions::new(
            access,
            (self.idle_timeout > 0).then(|| Duration::from_secs(self.idle_timeout)),
            self.toolchains,
            version,
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Tokio's runtime builds");

        match LocalSet::new().block_on(&runtime, NativeDaemon::serve(options)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");

                ExitCode::FAILURE
            }
        }
    }
}
