use std::path::{Path, PathBuf};

use greybel_daemon_server::DaemonAccess;
use greybel_data_manager::DataManager;
use greybel_toolchain::{ReleaseFeed, ReleaseVersion, ToolchainName};
use greyhack_setup::{Downloader, Platform};

use crate::data_folder::{DataFolder, DataFolderRole, DataFolderSource};

#[derive(Debug, Clone)]
pub struct DoctorOptions {
    /// This Greybel's release; `None` outside a Greybel installation, such as in the setup wizard, which then checks
    /// for the newest release.
    pub version: Option<String>,
    /// The folder of greybel and its companion programs; `None` outside a Greybel installation.
    pub program_folder: Option<PathBuf>,
    /// The programs in `program_folder` update themselves to a newer release, as a greybel installed on its own does;
    /// an editor's programs are updated with the editor.
    pub can_update_greybel: bool,
    pub toolchain_folder: PathBuf,
    pub data_folders: Vec<DataFolder>,
    pub minimum_available_bytes: u64,
    pub feed: ReleaseFeed,
    pub daemon_port: u16,
    /// Grey Hack's folder; `None` looks for it in `GREY_HACK_PATH`, then in the Steam libraries.
    pub game: Option<PathBuf>,
    /// The port the hook check connects to; `None` for the port of the hook's settings.
    pub hook_port: Option<HookPort>,
    pub platform: Platform,
    pub cache_folder: PathBuf,
    pub user_agent: String,
}

#[derive(Debug, Clone)]
pub struct HookPort {
    pub port: u16,
    pub origin: String,
}

impl DoctorOptions {
    #[must_use]
    pub fn find_toolchain_folder() -> PathBuf {
        DataManager::locate_or_temporary().toolchains_folder()
    }

    pub fn select_flag_folder(&mut self, role: DataFolderRole, path: &Path, flag: &'static str) {
        for folder in self
            .data_folders
            .iter_mut()
            .filter(|folder| folder.role == role)
        {
            // A relative environment variable can resolve to the same path.
            if std::path::absolute(&folder.path).ok().as_deref() != Some(path) {
                folder.source = DataFolderSource::Flag(flag);
            }

            path.clone_into(&mut folder.path);
        }
    }

    #[must_use]
    pub fn new(version: Option<&str>, platform: Platform) -> Self {
        let toolchain_folder = Self::find_toolchain_folder();

        Self {
            version: version.map(str::to_owned),
            program_folder: None,
            can_update_greybel: true,
            data_folders: DataFolder::locate(&toolchain_folder),
            minimum_available_bytes: DataFolder::MINIMUM_AVAILABLE_BYTES,
            toolchain_folder,
            feed: ReleaseFeed::new(),
            daemon_port: DaemonAccess::DEFAULT_PORT,
            game: None,
            hook_port: None,
            platform,
            cache_folder: Downloader::resolve_default_cache_folder(platform),
            user_agent: format!(
                "greybel/{}",
                match version {
                    Some(version) if ToolchainName::is_development(version) =>
                        ReleaseVersion::CURRENT,
                    Some(version) => version,
                    None => concat!("doctor-", env!("CARGO_PKG_VERSION")),
                }
            ),
        }
    }
}
