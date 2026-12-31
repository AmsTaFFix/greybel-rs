use std::path::Path;

use clap::{Args, Subcommand};
use greybel_daemon_client::{DaemonClient, RequestFailure};
use greybel_daemon_server::protocol::client::{
    ToolchainFailure, ToolchainLookupFailure, ToolchainRequest,
};
use greybel_toolchain::ReleaseArchive;

use super::CommandRuntime;
use super::options::DaemonOptions;
use crate::report::Failure;
use crate::update::CurrentRelease;

#[derive(Debug, Args)]
pub struct ToolchainCommand {
    #[command(flatten)]
    daemon: DaemonOptions,
    #[command(subcommand)]
    action: ToolchainAction,
}

#[derive(Debug, Subcommand)]
enum ToolchainAction {
    /// Lists the installed versions, newest first.
    List,
    /// Downloads and installs a version; `latest` installs the newest release.
    Install {
        /// A version such as `0.4.1`, or `latest`.
        version: String,
    },
    /// Removes an installed version that no running task uses.
    Remove { version: String },
    /// Prints the `greybel` program of an installed version, or of the newest one that meets `--requirement`.
    Path {
        version: String,
        /// A version requirement such as `^0.4` that another installed version may meet instead.
        #[arg(long, value_name = "REQUIREMENT")]
        requirement: Option<String>,
    },
}

impl ToolchainCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        runtime.block_on(async {
            let (access, command) = self.daemon.access()?;
            let client = DaemonClient::connect_or_start(&access, &command)
                .await
                .map_err(|failure| Self::create_failure(failure.to_string()))?;

            match self.action {
                ToolchainAction::List => Self::list(&client).await,
                ToolchainAction::Install { version } => Self::install(&client, version).await,
                ToolchainAction::Remove { version } => Self::remove(&client, &version).await,
                ToolchainAction::Path {
                    version,
                    requirement,
                } => Self::print_path(&client, &version, requirement.as_deref()).await,
            }
        })
    }

    async fn list(client: &DaemonClient) -> Result<(), Failure> {
        let toolchains = client
            .list_toolchains()
            .await
            .map_err(|failure| Self::create_failure(failure.to_string()))?;

        if toolchains.is_empty() {
            println!(
                "No versions are installed in {}.",
                client
                    .info()
                    .toolchain_folder
                    .as_deref()
                    .unwrap_or("the daemon's folder")
            );
        }

        for toolchain in toolchains {
            println!("{}  {}", toolchain.version, toolchain.folder);
        }

        Ok(())
    }

    async fn install(client: &DaemonClient, version: String) -> Result<(), Failure> {
        let version = if version == "latest" {
            CurrentRelease::create_lookup()
                .fetch_latest()
                .map_err(|error| Self::create_failure(error.to_string()))?
                .version
        } else {
            version
        };
        let toolchain = client
            .provide_toolchain(&ToolchainRequest {
                version,
                requirement: None,
            })
            .await
            .map_err(|failure| match failure {
                RequestFailure::Refusal(ToolchainLookupFailure::Toolchain { message }) => {
                    Self::create_failure(message)
                }
                failure => Self::create_failure(failure.to_string()),
            })?;

        println!(
            "greybel {} is installed in {}",
            toolchain.version, toolchain.folder
        );

        Ok(())
    }

    async fn remove(client: &DaemonClient, version: &str) -> Result<(), Failure> {
        client
            .remove_toolchain(version)
            .await
            .map_err(|failure| match failure {
                RequestFailure::Refusal(ToolchainFailure::Absent { version }) => {
                    Self::create_failure(format!("greybel {version} is not installed"))
                }
                RequestFailure::Refusal(ToolchainFailure::InUse { version }) => Self::create_failure(
                    format!("greybel {version} is in use: a running task's program is from it, or the daemon is"),
                ),
                RequestFailure::Refusal(ToolchainFailure::Unavailable { message }) => {
                    Self::create_failure(message)
                }
                failure => Self::create_failure(failure.to_string()),
            })?;
        println!("greybel {version} is removed.");

        Ok(())
    }

    async fn print_path(
        client: &DaemonClient,
        version: &str,
        requirement: Option<&str>,
    ) -> Result<(), Failure> {
        let toolchain = client
            .find_toolchain(&ToolchainRequest {
                version: version.to_owned(),
                requirement: requirement.map(str::to_owned),
            })
            .await
            .map_err(|failure| match failure {
                RequestFailure::Refusal(ToolchainLookupFailure::Toolchain { message }) => {
                    Self::create_failure(message)
                }
                failure => Self::create_failure(failure.to_string()),
            })?;

        println!(
            "{}",
            Path::new(&toolchain.folder)
                .join(ReleaseArchive::PROGRAM)
                .display()
        );

        Ok(())
    }

    fn create_failure(message: String) -> Failure {
        Failure::new("Toolchain error", message)
    }
}
