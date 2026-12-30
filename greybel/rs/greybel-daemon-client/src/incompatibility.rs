use std::fmt;

use greybel_daemon_server::protocol::admin::{TaskSummary, UpdateFailure};

use crate::{DaemonToolchainError, OpenFailure};

#[derive(Debug, Clone)]
pub struct Incompatibility {
    pub port: u16,
    pub version: Option<String>,
    pub failure: OpenFailure,
    pub is_update_automatic: bool,
}

impl Incompatibility {
    #[must_use]
    pub fn is_daemon_older(&self) -> bool {
        self.failure
            .version_refusal
            .as_ref()
            .is_some_and(duplex_client::VersionRefusal::is_provider_update)
    }
}

impl fmt::Display for Incompatibility {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "The Greybel daemon on port {}", self.port)?;

        if let Some(version) = &self.version {
            write!(formatter, " (greybel {version})")?;
        }

        write!(formatter, ": {}", self.failure)?;

        if self.is_daemon_older() && !self.is_update_automatic {
            formatter.write_str(
                " Run `greybel daemon update`, or let programs update it with `--daemon-auto-update`.",
            )?;
        }

        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct UpdateRefusal {
    pub port: u16,
    pub obstacle: UpdateObstacle,
}

#[derive(Debug, Clone)]
pub enum UpdateObstacle {
    Refusal(UpdateFailure),
    Closure,
    Toolchain(DaemonToolchainError),
}

impl UpdateRefusal {
    /// Every release since 1.0.0 prints it, and `DaemonToolchain` recognizes running tasks by it.
    pub(crate) const BUSY_TEXT: &str = "requires an update but has running tasks";

    #[must_use]
    pub const fn is_busy(&self) -> bool {
        matches!(
            self.obstacle,
            UpdateObstacle::Refusal(UpdateFailure::Busy { .. })
                | UpdateObstacle::Toolchain(DaemonToolchainError::Busy(_))
        )
    }

    fn write_tasks(formatter: &mut fmt::Formatter<'_>, tasks: &[TaskSummary]) -> fmt::Result {
        for (index, task) in tasks.iter().enumerate() {
            let separator = if index == 0 { "" } else { ", " };

            write!(formatter, "{separator}{} ({})", task.id, task.title)?;
        }

        Ok(())
    }
}

impl fmt::Display for UpdateRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let port = self.port;

        match &self.obstacle {
            UpdateObstacle::Refusal(UpdateFailure::Busy { tasks }) => {
                write!(
                    formatter,
                    "The Greybel daemon on port {port} {}: ",
                    Self::BUSY_TEXT
                )?;
                Self::write_tasks(formatter, tasks)?;

                formatter.write_str(
                    ". Wait for them to end, or run `greybel daemon update --force`, which stops them.",
                )
            }
            UpdateObstacle::Refusal(
                UpdateFailure::Toolchain { message }
                | UpdateFailure::Replacement { message }
                | UpdateFailure::Unavailable { message },
            ) => write!(
                formatter,
                "The Greybel daemon on port {port} couldn't be updated: {message}"
            ),
            // The daemon's own `greybel` already names the port.
            UpdateObstacle::Toolchain(
                DaemonToolchainError::Busy(message) | DaemonToolchainError::Failure(message),
            ) => formatter.write_str(message),
            UpdateObstacle::Toolchain(error) => write!(
                formatter,
                "The Greybel daemon on port {port} couldn't be updated: {error}"
            ),
            UpdateObstacle::Closure => write!(
                formatter,
                "The connection to the Greybel daemon on port {port} closed during its update"
            ),
        }
    }
}
