use std::path::{Path, PathBuf};

use greybel_endpoints::REPOSITORY;
use greybel_toolchain::{
    ReleaseArchive, ReleaseAsset, ReleaseFeed, ReleaseManifest, ToolchainStore,
};
use greyhack_setup::Downloader;

use crate::error::DoctorError;

pub struct SelfUpdate {
    folder: PathBuf,
}

impl Default for SelfUpdate {
    fn default() -> Self {
        Self::new()
    }
}

impl SelfUpdate {
    #[must_use]
    pub fn new() -> Self {
        Self {
            folder: std::env::temp_dir().join(format!("greybel-update-{}", std::process::id())),
        }
    }

    pub fn find_asset(release: &ReleaseManifest) -> Result<&ReleaseAsset, DoctorError> {
        release.asset().ok_or_else(|| {
            DoctorError::Update(format!(
                "greybel {} has no build for {}. Download a release from {REPOSITORY}/releases.",
                release.version,
                ReleaseFeed::TARGET
            ))
        })
    }

    /// Programs beside `greybel` are removed because the new version would reject them.
    pub fn install(
        &self,
        folder: &Path,
        store: &ToolchainStore,
        version: &str,
        asset: &ReleaseAsset,
        user_agent: &str,
    ) -> Result<(), DoctorError> {
        let failure = DoctorError::Update;
        let file_name = asset.file_name();
        let archive = Downloader::with_user_agent(self.folder.clone(), user_agent)
            .fetch(&asset.url, "", file_name, &asset.sha256)
            .map_err(|error| failure(error.to_string()))?;
        let programs = self.folder.join("programs");

        ReleaseArchive::extract_programs(&archive, &programs)
            .map_err(|error| failure(format!("{}: {error}", archive.display())))?;
        store
            .install_programs(version, &programs)
            .map_err(|error| {
                failure(format!(
                    "Couldn't install greybel {version} in {}: {error}. Nothing was replaced.",
                    store.folder().display()
                ))
            })?;

        if let Err(error) = self_replace::self_replace(programs.join(ReleaseArchive::PROGRAM)) {
            let current = std::env::current_exe()
                .map_or_else(|_| "greybel".to_owned(), |path| path.display().to_string());

            return Err(failure(format!(
                "Couldn't replace {current}: {error}. Download {} and replace it yourself.",
                asset.url
            )));
        }

        // Windows can't remove a running program; it stays until the next update.
        for name in ReleaseArchive::PROGRAMS {
            if name != "greybel" {
                let _ = std::fs::remove_file(ReleaseArchive::resolve_program_path(folder, name));
            }
        }

        Ok(())
    }
}

impl Drop for SelfUpdate {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
