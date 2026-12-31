use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use clap::Args;
use greybel_builder_client::{BuilderClient, DeployReport};
use greybel_daemon_client::{ClientToolchain, DaemonCommand, ProgramLauncher};
use greybel_daemon_server::{DAEMON_IDLE_TIMEOUT, DaemonAccess};
use greybel_doctor::DoctorOptions;
use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_toolchain::{ReleaseFeed, ToolchainName, ToolchainStore};

use crate::report::Failure;
use crate::update::CurrentRelease;

#[derive(Debug, Clone, Args)]
pub struct DaemonOptions {
    /// Port of this machine's daemon, which starts the command's runtime or builder and the world server of a run's
    /// seed, shared with other commands and editors. When no daemon runs there, the command starts one.
    #[arg(long, value_name = "PORT", env = "GREYBEL_DAEMON_PORT", default_value_t = DaemonAccess::DEFAULT_PORT, global = true)]
    pub daemon_port: u16,
    /// Seconds without connections and running tasks before a daemon started by this command stops; 0 never stops it.
    #[arg(long, value_name = "SECONDS", env = "GREYBEL_DAEMON_IDLE_TIMEOUT", default_value_t = DAEMON_IDLE_TIMEOUT.as_secs(), global = true)]
    pub daemon_idle_timeout: u64,
    /// Updates a daemon older than this program to the newest compatible release when the command connects to it,
    /// once no runs or builds use it; without, the command fails and suggests `greybel daemon update`.
    #[arg(long, env = "GREYBEL_DAEMON_AUTO_UPDATE", global = true)]
    pub daemon_auto_update: bool,
}

impl DaemonOptions {
    pub fn launcher(&self) -> Result<ProgramLauncher, Failure> {
        let (access, command) = self.access()?;

        Ok(ProgramLauncher::new(access, command))
    }

    pub async fn start_builder(
        &self,
        root: Uri,
        report: Rc<dyn DeployReport>,
    ) -> Result<BuilderClient, Failure> {
        let documents =
            FsProvider::new(PathResolution::new(Vec::<String>::new()).with_folders([root]));

        BuilderClient::start(&self.launcher()?, documents, report)
            .await
            .map_err(|error| Failure::new("Build error", error.to_string()))
    }

    pub fn access(&self) -> Result<(DaemonAccess, DaemonCommand), Failure> {
        let command = DaemonCommand::from_toolchain(
            Self::create_toolchain()?,
            Duration::from_secs(self.daemon_idle_timeout),
        );

        Ok((
            DaemonAccess::from_port(self.daemon_port),
            if self.daemon_auto_update && !ToolchainName::is_development(ToolchainName::current()) {
                command.with_automatic_update(ToolchainName::current())
            } else {
                command
            },
        ))
    }

    pub fn create_toolchain() -> Result<ClientToolchain, Failure> {
        Ok(ClientToolchain::new(
            ToolchainStore::new(
                DoctorOptions::find_toolchain_folder(),
                ReleaseFeed::new(),
                CurrentRelease::USER_AGENT,
            ),
            ToolchainName::current(),
            Some(Self::find_program_folder()?),
        ))
    }

    pub fn find_program_folder() -> Result<PathBuf, Failure> {
        std::env::current_exe()
            .map_err(|error| error.to_string())
            .and_then(|path| {
                path.parent()
                    .map(PathBuf::from)
                    .ok_or_else(|| "it has no folder".to_owned())
            })
            .map_err(|error| {
                Failure::new(
                    "Daemon error",
                    format!("greybel can't find its program file: {error}"),
                )
            })
    }
}
