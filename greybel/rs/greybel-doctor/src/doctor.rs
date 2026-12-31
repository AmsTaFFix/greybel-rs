use std::path::Path;

use greybel_daemon_client::ClientToolchain;
use greybel_daemon_server::DaemonAccess;
use greybel_toolchain::{ReleaseManifest, ToolchainName, ToolchainStore};
use greyhack_setup::bepinex::BepInExMajor;
use greyhack_setup::{Downloader, Setup};

use crate::daemon::{DaemonCheck, DaemonHost, LocalDaemonHost, TaskPolicy};
use crate::data_folder::DataFolderCheck;
use crate::error::DoctorError;
use crate::game::{DownloadSource, GameCheck, SetupSource};
use crate::options::DoctorOptions;
use crate::programs::ProgramCheck;
use crate::release::{ReleaseLookup, SelfUpdate};
use crate::report::{Check, DoctorReport, Fix};
use crate::toolchain::ToolchainCheck;

/// Checks only read: they never start a daemon or change a file. Fixes run one at a time, on request.
pub struct Doctor {
    options: DoctorOptions,
    daemon: Box<dyn DaemonHost>,
    source: Box<dyn SetupSource>,
}

impl Doctor {
    #[must_use]
    pub fn new(options: DoctorOptions) -> Self {
        let daemon = LocalDaemonHost::new(DaemonAccess::from_port(options.daemon_port));

        Self {
            options,
            daemon: Box::new(daemon),
            source: Box::new(DownloadSource),
        }
    }

    #[must_use]
    pub fn with_daemon(mut self, daemon: impl DaemonHost + 'static) -> Self {
        self.daemon = Box::new(daemon);

        self
    }

    #[must_use]
    pub fn with_source(mut self, source: impl SetupSource + 'static) -> Self {
        self.source = Box::new(source);

        self
    }

    #[must_use]
    pub const fn options(&self) -> &DoctorOptions {
        &self.options
    }

    #[must_use]
    pub fn check(&self) -> DoctorReport {
        let mut checks = self.check_greybel();

        checks.extend(self.check_game());

        DoctorReport { checks }
    }

    #[must_use]
    pub fn check_greybel(&self) -> Vec<Check> {
        let program_folder = self
            .options
            .program_folder
            .as_deref()
            .filter(|folder| !self.is_toolchain(folder));
        let is_development = self
            .options
            .version
            .as_deref()
            .is_some_and(ToolchainName::is_development);
        let release_folder = program_folder.filter(|_| self.options.can_update_greybel);
        let latest = ((release_folder.is_some() && !is_development)
            || self.options.version.is_none())
        .then(|| {
            self.create_release_lookup()
                .fetch_latest()
                .map_err(|error| error.to_string())
        });
        let version = match (&self.options.version, &latest) {
            (Some(version), _) => Ok(version.clone()),
            (None, Some(Ok(latest))) => Ok(latest.version.clone()),
            (None, Some(Err(error))) => Err(error.clone()),
            (None, None) => Err("no release is known".to_owned()),
        };
        let mut checks = Vec::new();

        if let (Some(folder), Some(version)) = (&self.options.program_folder, &self.options.version)
        {
            let toolchain_folder = self.create_toolchain_store().resolve_folder(version);
            let programs = ProgramCheck::new(folder, &toolchain_folder, version);

            checks.push(programs.check_blocks());

            match (release_folder, &latest) {
                (Some(_), _) if is_development => checks.push(programs.check_development()),
                (Some(_), Some(latest)) => checks.push(programs.check_release(latest)),
                _ => {}
            }
        }

        checks.push(
            ToolchainCheck::new(&self.create_toolchain_store())
                .check(version.as_deref().map_err(String::as_str)),
        );
        checks.push(
            DataFolderCheck::new(
                &self.options.data_folders,
                self.options.minimum_available_bytes,
            )
            .check(),
        );
        checks.extend(DaemonCheck::new(self.daemon.as_ref()).check(version.as_deref().ok()));

        checks
    }

    #[must_use]
    pub fn check_game(&self) -> Vec<Check> {
        GameCheck::new(&self.options).check()
    }

    pub fn apply(
        &self,
        fix: &Fix,
        tasks: TaskPolicy,
        progress: &mut dyn FnMut(String),
    ) -> Result<(), DoctorError> {
        match fix {
            Fix::UpdateGreybel { version } => self.install_release(version, progress),
            Fix::InstallToolchain { version } => {
                progress(format!(
                    "Installing greybel {version} in {}",
                    self.options.toolchain_folder.display()
                ));

                // Toolchain installations have no adjacent programs to copy.
                let programs = self
                    .options
                    .program_folder
                    .clone()
                    .filter(|folder| !self.is_toolchain(folder));
                let toolchain =
                    ClientToolchain::new(self.create_toolchain_store(), version, programs)
                        .install()?;

                progress(format!(
                    "Installed greybel {} in {}",
                    toolchain.version,
                    toolchain.folder.display()
                ));

                Ok(())
            }
            Fix::UpdateDaemon { version } => {
                let result = self.daemon.update(version, tasks)?;

                progress(format!(
                    "The daemon on port {} is greybel {} (process {}).",
                    self.daemon.port(),
                    result.version,
                    result.pid
                ));

                Ok(())
            }
            Fix::StopDaemon { pid } => {
                self.daemon.stop(*pid)?;
                progress(format!(
                    "Killed greybel-daemon (PID {pid}) on port {}.",
                    self.daemon.port()
                ));

                Ok(())
            }
            Fix::InstallBepInEx { major } => {
                let major = BepInExMajor::from_number(*major).ok_or_else(|| {
                    DoctorError::Unavailable(format!(
                        "BepInEx {major} doesn't exist; use 5 (stable) or 6 (beta)."
                    ))
                })?;

                self.change_game(|setup, _| {
                    setup
                        .install_bepinex(&self.source.bepinex(major), progress)
                        .map(drop)
                })
            }
            Fix::InstallHook { .. } => self.change_game(|setup, downloader| {
                let source = self.source.hook(downloader)?;

                setup.install_hook(None, &source, progress).map(drop)
            }),
            Fix::RemoveDuplicateSteamApi => {
                self.change_game(|setup, _| setup.remove_duplicate_steam_api(progress))
            }
            Fix::SetFeatures { features } => {
                self.change_game(|setup, _| setup.configure_features(features, progress))
            }
        }
    }

    fn install_release(
        &self,
        version: &str,
        progress: &mut dyn FnMut(String),
    ) -> Result<(), DoctorError> {
        let folder = self.options.program_folder.as_deref().ok_or_else(|| {
            DoctorError::Unavailable(
                "This program isn't part of a Greybel installation.".to_owned(),
            )
        })?;
        let lookup = self.create_release_lookup();
        let release: ReleaseManifest = lookup.fetch_release(version)?;
        let asset = SelfUpdate::find_asset(&release)?;
        let store = self.create_toolchain_store();

        progress(format!(
            "Downloading greybel {} from {}",
            release.version, asset.url
        ));
        SelfUpdate::new().install(folder, &store, &release.version, asset, lookup.user_agent())?;
        progress(format!(
            "Installed greybel {} in {} and replaced greybel in {}",
            release.version,
            store.folder().join(&release.version).display(),
            folder.display()
        ));

        Ok(())
    }

    fn change_game(
        &self,
        change: impl FnOnce(&Setup<'_>, &Downloader) -> greyhack_setup::SetupResult<()>,
    ) -> Result<(), DoctorError> {
        let game = GameCheck::require(&self.options)?;
        let downloader = Downloader::new(self.options.cache_folder.clone());
        let setup = Setup::new(game, self.options.platform, &downloader);

        change(&setup, &downloader).map_err(DoctorError::from)
    }

    fn create_toolchain_store(&self) -> ToolchainStore {
        ToolchainStore::new(
            self.options.toolchain_folder.clone(),
            self.options.feed.clone(),
            &self.options.user_agent,
        )
    }

    fn create_release_lookup(&self) -> ReleaseLookup {
        ReleaseLookup::new(self.options.feed.clone(), &self.options.user_agent)
    }

    /// A greybel of the toolchain store, such as VS Code's, is updated with its editor, not by itself.
    fn is_toolchain(&self, folder: &Path) -> bool {
        let canonicalize =
            |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        let store = canonicalize(&self.options.toolchain_folder);
        let development_folder =
            store.join(ToolchainName::DEVELOPMENT_PREFIX.trim_end_matches('/'));

        folder
            .parent()
            .map(canonicalize)
            .is_some_and(|parent| parent == store || parent == development_folder)
    }
}
