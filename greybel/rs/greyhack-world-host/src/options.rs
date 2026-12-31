use std::path::PathBuf;
#[cfg(feature = "program")]
use std::time::Duration;

use clap::{Args, FromArgMatches};

#[derive(Args, Clone, Debug)]
pub struct ServeOptions {
    /// Listen on this TCP port; 0 selects any free port.
    #[arg(long, default_value_t = 0)]
    pub port: u16,
    /// Seed used to generate a new world.
    #[arg(long, default_value = "test")]
    pub seed: String,
    /// Load and save this database file instead of the seed's world in the worlds folder.
    #[arg(long, conflicts_with = "memory")]
    pub database: Option<PathBuf>,
    /// Folder of saved worlds, one per seed, indexed by `worlds.json` [default: `greybel/worlds` in the user's data
    /// folder].
    #[arg(long, value_name = "FOLDER", env = "GREYBEL_WORLDS", global = true)]
    pub worlds: Option<PathBuf>,
    /// Store the world in memory only, so its changes are lost when the server stops.
    #[arg(long)]
    pub memory: bool,
    /// Stop after this many seconds without connections; 0 never stops. Without it, the server runs until its
    /// standard input closes.
    #[arg(long, value_name = "SECONDS")]
    pub idle_timeout: Option<u64>,
}

impl ServeOptions {
    pub fn try_parse(arguments: &[String]) -> Result<Self, clap::Error> {
        let command = Self::augment_args(clap::Command::new("greyhack-world-server"));
        let matches = command.try_get_matches_from(
            std::iter::once("greyhack-world-server").chain(arguments.iter().map(String::as_str)),
        )?;

        Self::from_arg_matches(&matches)
    }
}

#[cfg(feature = "program")]
pub(crate) enum Lifetime {
    Input,
    Idle(Duration),
    Endless,
}

#[cfg(feature = "program")]
impl ServeOptions {
    pub(crate) fn lifetime(&self) -> Lifetime {
        match self.idle_timeout {
            None => Lifetime::Input,
            Some(0) => Lifetime::Endless,
            Some(seconds) => Lifetime::Idle(Duration::from_secs(seconds)),
        }
    }
}
