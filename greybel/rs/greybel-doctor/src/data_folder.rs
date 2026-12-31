#![allow(unsafe_code)]

use std::io;
use std::path::{Path, PathBuf};

use greybel_data_manager::DataManager;

use crate::report::{Check, CheckId, CheckState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataFolderRole {
    Root,
    Toolchains,
    Daemon,
    Worlds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataFolderSource {
    Default,
    Variable,
    Flag(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataFolder {
    pub role: DataFolderRole,
    pub path: PathBuf,
    pub source: DataFolderSource,
}

enum FolderFailure {
    NotWritable(io::Error),
    ReadOnlyVolume,
    Uncreatable { parent: PathBuf, error: io::Error },
}

pub struct DataFolderCheck<'a> {
    folders: &'a [DataFolder],
    minimum_available_bytes: u64,
}

impl DataFolderRole {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Root => "data folder",
            Self::Toolchains => "toolchain store",
            Self::Daemon => "daemon folder",
            Self::Worlds => "worlds folder",
        }
    }

    #[must_use]
    pub const fn variable(self) -> Option<&'static str> {
        match self {
            Self::Root => None,
            Self::Toolchains => Some(DataManager::TOOLCHAINS_VARIABLE),
            Self::Daemon => Some(DataManager::DAEMON_FOLDER_VARIABLE),
            Self::Worlds => Some(DataManager::WORLDS_VARIABLE),
        }
    }
}

impl DataFolder {
    pub const MINIMUM_AVAILABLE_BYTES: u64 = 1 << 30;

    #[must_use]
    pub fn locate(toolchain_folder: &Path) -> Vec<Self> {
        let manager = DataManager::locate_or_temporary();
        let create = |role: DataFolderRole, path: PathBuf| Self {
            role,
            path,
            source: if role
                .variable()
                .and_then(std::env::var_os)
                .is_some_and(|value| !value.is_empty())
            {
                DataFolderSource::Variable
            } else {
                DataFolderSource::Default
            },
        };

        vec![
            create(DataFolderRole::Root, manager.root().clone()),
            create(DataFolderRole::Toolchains, toolchain_folder.to_owned()),
            create(DataFolderRole::Daemon, manager.daemon_folder()),
            create(DataFolderRole::Worlds, manager.worlds_folder()),
        ]
    }

    fn describe(&self) -> String {
        let setting = match self.source {
            DataFolderSource::Default => None,
            DataFolderSource::Variable => self.role.variable(),
            DataFolderSource::Flag(flag) => Some(flag),
        };

        match setting {
            Some(setting) => format!(
                "the {} {} ({setting})",
                self.role.title(),
                self.path.display()
            ),
            None => format!("the {} {}", self.role.title(), self.path.display()),
        }
    }

    fn describe_alternative(&self) -> String {
        match (self.source, self.role.variable()) {
            (DataFolderSource::Flag(flag), _) => format!(", or pass another folder to {flag}"),
            (_, Some(variable)) => format!(", or set {variable} to another folder"),
            (_, None) => String::new(),
        }
    }
}

impl<'a> DataFolderCheck<'a> {
    const TITLE: &'static str = "Data folder";

    #[must_use]
    pub const fn new(folders: &'a [DataFolder], minimum_available_bytes: u64) -> Self {
        Self {
            folders,
            minimum_available_bytes,
        }
    }

    /// Probes the nearest existing ancestor without creating missing folders; checks the root only when another folder
    /// is beneath it.
    #[must_use]
    pub fn check(&self) -> Check {
        let folders: Vec<&DataFolder> = self
            .folders
            .iter()
            .filter(|folder| folder.role != DataFolderRole::Root || self.is_used(&folder.path))
            .collect();
        let mut problems = Vec::new();
        let mut manuals = Vec::new();
        let mut least_available: Option<(u64, &DataFolder)> = None;

        for folder in &folders {
            match Self::probe(&folder.path) {
                Ok(ancestor) => {
                    if let Some(available) = Self::read_available_bytes(&ancestor)
                        && least_available.is_none_or(|(least, _)| available < least)
                    {
                        least_available = Some((available, folder));
                    }
                }
                Err(failure) => {
                    let (problem, manual) = Self::describe_failure(folder, failure);

                    problems.push(problem);
                    manuals.push(manual);
                }
            }
        }

        if !problems.is_empty() {
            return Check::new(
                CheckId::DataFolder,
                CheckState::Problem,
                Self::TITLE,
                problems.join(" "),
            )
            .with_manual(manuals.join(" "));
        }

        let description = Self::join(&folders);

        match least_available {
            Some((available, folder)) if available < self.minimum_available_bytes => Check::new(
                CheckId::DataFolder,
                CheckState::Warning,
                Self::TITLE,
                format!(
                    "Only {} MB are free on the volume of {}.",
                    available / (1 << 20),
                    folder.describe()
                ),
            )
            .with_manual(format!(
                "Free space on the volume of {}{}.",
                folder.path.display(),
                folder.describe_alternative()
            )),
            _ => Check::new(
                CheckId::DataFolder,
                CheckState::Ok,
                Self::TITLE,
                format!("Greybel can write to {description}."),
            ),
        }
    }

    fn is_used(&self, root: &Path) -> bool {
        self.folders
            .iter()
            .any(|folder| folder.role != DataFolderRole::Root && folder.path.starts_with(root))
    }

    fn join(folders: &[&DataFolder]) -> String {
        let descriptions: Vec<String> = folders.iter().map(|folder| folder.describe()).collect();

        match descriptions.split_last() {
            Some((last, others)) if !others.is_empty() => {
                format!("{} and {last}", others.join(", "))
            }
            _ => descriptions.concat(),
        }
    }

    fn probe(path: &Path) -> Result<PathBuf, FolderFailure> {
        let Some(ancestor) = path.ancestors().find(|folder| folder.exists()) else {
            return Err(FolderFailure::Uncreatable {
                parent: path.to_owned(),
                error: io::Error::from(io::ErrorKind::NotFound),
            });
        };
        let failure = |error: io::Error| {
            if error.kind() == io::ErrorKind::ReadOnlyFilesystem {
                FolderFailure::ReadOnlyVolume
            } else if ancestor == path {
                FolderFailure::NotWritable(error)
            } else {
                FolderFailure::Uncreatable {
                    parent: ancestor.to_owned(),
                    error,
                }
            }
        };

        if !ancestor.is_dir() {
            return Err(failure(io::Error::from(io::ErrorKind::NotADirectory)));
        }

        let probe = ancestor.join(format!(".greybel-write-probe-{}", std::process::id()));

        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)
            .map_err(failure)?;
        std::fs::remove_file(&probe).map_err(failure)?;

        Ok(ancestor.to_owned())
    }

    fn describe_failure(folder: &DataFolder, failure: FolderFailure) -> (String, String) {
        let path = folder.path.display();
        let alternative = folder.describe_alternative();
        let mut description = folder.describe();

        if let Some(first) = description.get_mut(..1) {
            first.make_ascii_uppercase();
        }

        match failure {
            FolderFailure::NotWritable(error) => (
                format!("{description} isn't writable: {error}."),
                format!("Make {path} writable for your user{alternative}."),
            ),
            FolderFailure::ReadOnlyVolume => (
                format!("{description} is on a read-only volume."),
                match (folder.source, folder.role.variable()) {
                    (DataFolderSource::Flag(flag), _) => {
                        format!("Pass {flag} a folder on a writable volume.")
                    }
                    (_, Some(variable)) => {
                        format!("Set {variable} to a folder on a writable volume.")
                    }
                    (_, None) => format!("Make the volume of {path} writable."),
                },
            ),
            FolderFailure::Uncreatable { parent, error } => (
                format!(
                    "{description} doesn't exist and can't be created in {}: {error}.",
                    parent.display()
                ),
                format!("Create {path}{alternative}."),
            ),
        }
    }

    #[cfg(unix)]
    fn read_available_bytes(path: &Path) -> Option<u64> {
        let statistics = rustix::fs::statvfs(path).ok()?;

        Some(statistics.f_bavail.saturating_mul(statistics.f_frsize))
    }

    #[cfg(windows)]
    fn read_available_bytes(path: &Path) -> Option<u64> {
        use std::os::windows::ffi::OsStrExt as _;

        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

        let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut available = 0;

        // SAFETY: `wide` ends with a null and outlives the call; the other outputs are optional.
        let status = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &raw mut available,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };

        (status != 0).then_some(available)
    }
}
