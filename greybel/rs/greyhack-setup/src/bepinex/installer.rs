use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use super::{BepInExInstallation, BepInExLauncher, BepInExRelease};
use crate::error::{SetupError, SetupResult};
use crate::game::{GameLayout, GameProcess, SystemGameProcess};

pub struct BepInExInstaller<'a> {
    game: &'a GameLayout,
    process: &'a dyn GameProcess,
}

impl<'a> BepInExInstaller<'a> {
    const FOLDERS: [&'static str; 5] = ["core", "patchers", "cache", "unity-libs", "interop"];
    const LOADER_FILES: [&'static str; 9] = [
        BepInExLauncher::FILE_NAME,
        "libdoorstop.dylib",
        "libdoorstop.so",
        "libdoorstop_x64.so",
        "libdoorstop_x86.so",
        "winhttp.dll",
        "doorstop_config.ini",
        ".doorstop_version",
        "changelog.txt",
    ];

    #[must_use]
    pub fn new(game: &'a GameLayout) -> Self {
        Self::with_process(game, &SystemGameProcess)
    }

    #[must_use]
    pub fn with_process(game: &'a GameLayout, process: &'a dyn GameProcess) -> Self {
        Self { game, process }
    }

    #[must_use]
    pub fn has_release(&self, release: &BepInExRelease) -> bool {
        BepInExInstallation::detect(self.game).is_some_and(|installation| {
            installation.major == release.major && installation.version == release.version
        })
    }

    pub fn install(&self, archive: &Path) -> SetupResult<BepInExInstallation> {
        let file = File::open(archive).map_err(SetupError::map_io(archive))?;
        let mut zip =
            ZipArchive::new(file).map_err(|error| Self::create_archive_error(archive, &error))?;

        if !zip
            .file_names()
            .any(|name| name.is_ok_and(|name| name.starts_with("BepInEx/core/")))
        {
            return Err(SetupError::ArchiveNotBepInEx(archive.to_path_buf()));
        }

        self.check_process()?;
        self.remove_files()?;
        self.extract(archive, &mut zip)?;

        let installation = BepInExInstallation::detect(self.game)
            .ok_or_else(|| SetupError::BepInExAbsentAfterInstall(archive.to_path_buf()))?;
        let launcher = BepInExLauncher::new(self.game);

        if let Some(architectures) = BepInExLauncher::select_architectures(installation.major)
            && launcher.architectures().is_some()
        {
            launcher.prefer_architectures(architectures)?;
        }

        Ok(installation)
    }

    pub fn remove(&self) -> SetupResult<()> {
        self.check_process()?;

        self.remove_files()
    }

    fn check_process(&self) -> SetupResult<()> {
        if self.process.is_active(self.game) {
            return Err(SetupError::GameActive);
        }

        Ok(())
    }

    fn remove_files(&self) -> SetupResult<()> {
        let folder = self.game.folder();
        let bepinex = self.game.bepinex_folder();

        for file in Self::LOADER_FILES {
            Self::remove_file(&folder.join(file))?;
        }

        for name in Self::FOLDERS {
            let path = bepinex.join(name);

            if path.is_dir() {
                std::fs::remove_dir_all(&path).map_err(SetupError::map_io(&path))?;
            }
        }

        if let Ok(entries) = std::fs::read_dir(&bepinex) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();

                if name.starts_with("LogOutput") && name.ends_with(".log") {
                    Self::remove_file(&entry.path())?;
                }
            }
        }

        Ok(())
    }

    fn extract(&self, archive: &Path, zip: &mut ZipArchive<File>) -> SetupResult<()> {
        let folder = self.game.folder();

        for index in 0..zip.len() {
            let mut entry = zip
                .by_index(index)
                .map_err(|error| Self::create_archive_error(archive, &error))?;
            let Some(relative) = entry.enclosed_name() else {
                continue;
            };
            let path = folder.join(relative);

            if entry.is_dir() {
                std::fs::create_dir_all(&path).map_err(SetupError::map_io(&path))?;

                continue;
            }

            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(SetupError::map_io(parent))?;
            }

            let mut output = File::create(&path).map_err(SetupError::map_io(&path))?;

            io::copy(&mut entry, &mut output).map_err(SetupError::map_io(&path))?;
            Self::make_executable(&path, entry.unix_mode())?;
        }

        Ok(())
    }

    #[cfg(unix)]
    fn make_executable(path: &Path, mode: Option<u32>) -> SetupResult<()> {
        use std::os::unix::fs::PermissionsExt;

        let is_launcher = path
            .file_name()
            .is_some_and(|name| name == BepInExLauncher::FILE_NAME);

        if !is_launcher && mode.is_none_or(|mode| mode & 0o111 == 0) {
            return Ok(());
        }

        let mut permissions = std::fs::metadata(path)
            .map_err(SetupError::map_io(path))?
            .permissions();

        permissions.set_mode(permissions.mode() | 0o111);

        std::fs::set_permissions(path, permissions).map_err(SetupError::map_io(path))
    }

    #[cfg(not(unix))]
    #[expect(clippy::unnecessary_wraps, reason = "matches the Unix version")]
    fn make_executable(_path: &Path, _mode: Option<u32>) -> SetupResult<()> {
        Ok(())
    }

    fn remove_file(path: &Path) -> SetupResult<()> {
        match std::fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(SetupError::map_io(path)(error))
            }
            _ => Ok(()),
        }
    }

    fn create_archive_error(archive: &Path, error: &zip::result::ZipError) -> SetupError {
        SetupError::Archive {
            path: PathBuf::from(archive),
            message: error.to_string(),
        }
    }
}
