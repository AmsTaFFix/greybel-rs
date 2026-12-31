use std::cell::Cell;
use std::path::Path;
use std::time::{Duration, Instant};

use greybel_toolchain::{Toolchain, ToolchainLease, ToolchainStore};

use crate::protocol::host::UpdateFailure;
use crate::protocol::server::{
    Program, StartFailure, ToolchainFailure, ToolchainInfo, ToolchainLookupFailure,
    ToolchainRequest,
};
use crate::{ProgramLocation, ToolchainInstallMode, UpdateTarget};

pub(super) struct ProgramLocator {
    toolchains: Option<ToolchainStore>,
    last_prune: Cell<Option<Instant>>,
}

impl ProgramLocator {
    pub(super) const IDLE_LIMIT: Duration = Duration::from_hours(30 * 24);
    const PRUNE_INTERVAL: Duration = Duration::from_hours(1);

    pub(super) const fn new(toolchains: Option<ToolchainStore>) -> Self {
        Self {
            toolchains,
            last_prune: Cell::new(None),
        }
    }

    pub(super) fn acquire_lease(&self, version: &str) -> Option<ToolchainLease> {
        self.toolchains.as_ref()?.acquire_lease(version).ok()
    }

    pub(super) fn toolchain_folder(&self) -> Option<&Path> {
        self.toolchains.as_ref().map(ToolchainStore::folder)
    }

    pub(super) async fn locate_toolchain(
        &self,
        request: &ToolchainRequest,
        install_mode: ToolchainInstallMode,
    ) -> Result<Toolchain, ToolchainLookupFailure> {
        let store = self
            .toolchains
            .clone()
            .ok_or_else(|| ToolchainLookupFailure::Toolchain {
                message: "the daemon installs no versions of greybel".to_owned(),
            })?;
        let version = request.version.clone();
        let requirement = request.requirement.clone();

        tokio::task::spawn_blocking(move || {
            let toolchain = match install_mode {
                ToolchainInstallMode::Install => {
                    store.find_or_install(&version, requirement.as_deref())?
                }
                ToolchainInstallMode::Lookup => store
                    .find(&version, requirement.as_deref())?
                    .ok_or(greybel_toolchain::ToolchainError::Absent { version })?,
            };

            if let Err(error) = store.record_use(&toolchain.version) {
                eprintln!(
                    "The use of greybel {} isn't recorded: {error}",
                    toolchain.version
                );
            }

            Ok::<_, greybel_toolchain::ToolchainError>(toolchain)
        })
        .await
        .map_err(|error| ToolchainLookupFailure::Toolchain {
            message: error.to_string(),
        })?
        .map_err(|error| ToolchainLookupFailure::Toolchain {
            message: error.to_string(),
        })
    }

    pub(super) fn find_program(
        toolchain: &Toolchain,
        program: Program,
    ) -> Result<ProgramLocation, StartFailure> {
        let path = toolchain.folder.join(program.platform_executable_name());

        if !path.is_file() {
            return Err(StartFailure::MissingProgram {
                program,
                program_folder: toolchain.folder.display().to_string(),
            });
        }

        Ok(ProgramLocation {
            path,
            toolchain_version: Some(toolchain.version.clone()),
        })
    }

    pub(super) async fn resolve_update_version(
        &self,
        version: Option<&str>,
        requirement: Option<&str>,
    ) -> Result<String, UpdateFailure> {
        let store = self.update_store()?;

        if let (Some(version), None) = (version, requirement) {
            return Ok(version.to_owned());
        }

        let version = version.map(str::to_owned);
        let requirement = requirement.map(str::to_owned);

        tokio::task::spawn_blocking(move || {
            let newest_version = store.fetch_newest_release();

            match (newest_version, version, requirement) {
                (Ok(newest_version), _, Some(requirement))
                    if ToolchainStore::meets(&newest_version, &requirement)? =>
                {
                    Ok(newest_version)
                }
                (_, Some(version), _) => Ok(version),
                (newest_version, None, _) => newest_version,
            }
        })
        .await
        .map_err(|error| UpdateFailure::Toolchain {
            message: error.to_string(),
        })?
        .map_err(
            |error: greybel_toolchain::ToolchainError| UpdateFailure::Toolchain {
                message: error.to_string(),
            },
        )
    }

    pub(super) async fn install_daemon(
        &self,
        version: &str,
    ) -> Result<UpdateTarget, UpdateFailure> {
        let store = self.update_store()?;
        let version = version.to_owned();
        let toolchain = tokio::task::spawn_blocking(move || store.install(&version))
            .await
            .map_err(|error| UpdateFailure::Toolchain {
                message: error.to_string(),
            })?
            .map_err(|error| UpdateFailure::Toolchain {
                message: error.to_string(),
            })?;
        let program = toolchain
            .folder
            .join(format!("greybel-daemon{}", std::env::consts::EXE_SUFFIX));

        if !program.is_file() {
            return Err(UpdateFailure::Toolchain {
                message: format!("greybel {} has no greybel-daemon", toolchain.version),
            });
        }

        Ok(UpdateTarget {
            version: toolchain.version,
            program,
        })
    }

    fn update_store(&self) -> Result<ToolchainStore, UpdateFailure> {
        self.toolchains
            .clone()
            .ok_or_else(|| UpdateFailure::Unavailable {
                message: "the daemon installs no versions of greybel".to_owned(),
            })
    }

    pub(super) async fn list(&self) -> Vec<ToolchainInfo> {
        let Some(store) = self.toolchains.clone() else {
            return Vec::new();
        };

        tokio::task::spawn_blocking(move || {
            store
                .list()
                .into_iter()
                .map(|toolchain| ToolchainInfo {
                    version: toolchain.version,
                    folder: toolchain.folder.display().to_string(),
                    last_use: toolchain.last_use,
                })
                .collect()
        })
        .await
        .unwrap_or_default()
    }

    pub(super) async fn remove(&self, version: &str) -> Result<ToolchainInfo, ToolchainFailure> {
        let store = self
            .toolchains
            .clone()
            .ok_or_else(|| ToolchainFailure::Unavailable {
                message: "the daemon installs no versions of greybel".to_owned(),
            })?;
        let version = version.to_owned();

        tokio::task::spawn_blocking(move || {
            let toolchain = store
                .list()
                .into_iter()
                .find(|toolchain| toolchain.version == version)
                .ok_or_else(|| ToolchainFailure::Absent {
                    version: version.clone(),
                })?;

            store.remove(&version).map_err(|error| match error {
                greybel_toolchain::ToolchainError::InUse { version } => {
                    ToolchainFailure::InUse { version }
                }
                error => ToolchainFailure::Unavailable {
                    message: error.to_string(),
                },
            })?;

            Ok(ToolchainInfo {
                version: toolchain.version,
                folder: toolchain.folder.display().to_string(),
                last_use: toolchain.last_use,
            })
        })
        .await
        .unwrap_or_else(|error| {
            Err(ToolchainFailure::Unavailable {
                message: error.to_string(),
            })
        })
    }

    pub(super) async fn prune(&self, exceptions: Vec<String>) {
        let now = Instant::now();

        if self
            .last_prune
            .get()
            .is_some_and(|last_prune| now.duration_since(last_prune) < Self::PRUNE_INTERVAL)
        {
            return;
        }

        self.last_prune.set(Some(now));

        if let Some(store) = self.toolchains.clone() {
            let _ = tokio::task::spawn_blocking(move || store.prune(Self::IDLE_LIMIT, &exceptions))
                .await;
        }
    }
}
