use std::path::PathBuf;
use std::time::Duration;

use clap::Args;
use greybel_daemon_client::ProgramLauncher;
use greybel_runtime_client::{
    DEFAULT_IDLE_TIMEOUT, RuntimeWorld, WorldServerCommand, WorldService,
};

use super::DaemonOptions;
use crate::report::Failure;

#[derive(Debug, Clone, Args)]
pub struct WorldOptions {
    /// Address of a world server to run programs in, instead of the seed's world server of this machine's daemon.
    #[arg(long, value_name = "ADDRESS", global = true)]
    pub world: Option<String>,
    /// Run programs in a world server of their own, which the daemon stores in memory, instead of the seed's world
    /// server shared with other commands and editors. `--world` takes precedence.
    #[arg(long, env = "GREYBEL_OWN_WORLD", global = true)]
    pub own_world: bool,
    #[command(flatten)]
    pub daemon: DaemonOptions,
    /// Seconds without connections before a world server started for this command stops; 0 disables the timeout.
    #[arg(long, value_name = "SECONDS", default_value_t = DEFAULT_IDLE_TIMEOUT.as_secs(), global = true)]
    pub world_idle_timeout: u64,
    /// Folder where a world server started for this command saves each seed's world, relative to the current folder
    /// [default: `greybel/worlds` in the user's data folder].
    #[arg(long, value_name = "FOLDER", env = "GREYBEL_WORLDS", global = true, value_parser = Self::parse_worlds)]
    pub worlds: Option<PathBuf>,
}

impl WorldOptions {
    /// The daemon's world server and the doctor run in other folders, so they get the absolute path.
    fn parse_worlds(value: &str) -> Result<PathBuf, String> {
        std::path::absolute(value).map_err(|error| error.to_string())
    }

    pub fn runtime_world(&self) -> Result<RuntimeWorld, Failure> {
        if let Some(address) = &self.world {
            return Ok(RuntimeWorld::Address(address.clone()));
        }

        let service = self.world_service()?;

        Ok(if self.own_world {
            RuntimeWorld::Private(service)
        } else {
            RuntimeWorld::Service(service)
        })
    }

    pub fn launcher(&self) -> Result<ProgramLauncher, Failure> {
        self.daemon.launcher()
    }

    pub fn world_service(&self) -> Result<WorldService, Failure> {
        let (access, daemon) = self.daemon.access()?;

        Ok(WorldService::new(
            access,
            daemon,
            WorldServerCommand::new(Vec::<String>::new()).with_worlds(self.worlds.clone()),
            Duration::from_secs(self.world_idle_timeout),
        ))
    }
}
