use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use greyhack_setup::{Downloader, SetupError};
use semver::{Version, VersionReq};

use crate::index::{ToolchainIndex, ToolchainRecord};
use crate::name::ToolchainName;
use crate::release::{ReleaseArchive, ReleaseFeed, ReleaseVersion};

#[derive(Debug, thiserror::Error)]
pub enum ToolchainError {
    #[error("{0}")]
    Download(#[from] SetupError),
    #[error("greybel {version} has no build for {target}")]
    MissingTarget { version: String, target: String },
    #[error("\"{version}\" is not a greybel version")]
    InvalidVersion { version: String },
    #[error("\"{requirement}\" is not a version requirement: {message}")]
    InvalidRequirement {
        requirement: String,
        message: String,
    },
    #[error("greybel {version} is not installed")]
    Absent { version: String },
    #[error("greybel {version} is in use by a running program")]
    InUse { version: String },
    #[error(
        "greybel {version} is a development build and isn't installed in {}; run `{}` in its checkout",
        folder.display(),
        ToolchainName::BUILD_COMMAND
    )]
    Unbuilt { version: String, folder: PathBuf },
    #[error("the programs in {} aren't greybel {version}", folder.display())]
    Mismatch { version: String, folder: PathBuf },
    #[error("greybel {version} in {} lacks {programs}", folder.display())]
    Incomplete {
        version: String,
        folder: PathBuf,
        programs: String,
    },
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toolchain {
    pub version: String,
    pub folder: PathBuf,
    pub last_use: u64,
}

impl Toolchain {
    #[must_use]
    pub fn greybel_path(&self) -> PathBuf {
        self.folder.join(ReleaseArchive::PROGRAM)
    }
}

/// The OS also releases the lock when the process ends.
#[derive(Debug)]
pub struct ToolchainLease {
    file: std::fs::File,
}

impl Drop for ToolchainLease {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

impl ToolchainLease {
    fn open_lock(path: &Path) -> Result<std::fs::File, ToolchainError> {
        let to_io_error = |source| ToolchainError::Io {
            path: path.to_owned(),
            source,
        };

        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(to_io_error)?;
        }

        std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(to_io_error)
    }
}

#[derive(Debug, Clone)]
pub struct ToolchainStore {
    folder: PathBuf,
    feed: ReleaseFeed,
    user_agent: String,
}

/// The mutex serializes installs in this process; the file lock serializes other processes.
static INSTALLS: Mutex<()> = Mutex::new(());
static TEMPORARY_FILES: AtomicU64 = AtomicU64::new(0);

impl ToolchainStore {
    const DOWNLOADS: &'static str = ".downloads";
    const INDEX: &'static str = "toolchains.json";
    /// Outside the versions' folders, so a version's folder can be removed.
    const LOCKS: &'static str = ".locks";
    const USE_PRECISION: Duration = Duration::from_hours(1);

    #[must_use]
    pub fn new(folder: PathBuf, feed: ReleaseFeed, user_agent: &str) -> Self {
        Self {
            folder,
            feed,
            user_agent: user_agent.to_owned(),
        }
    }

    #[must_use]
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    #[must_use]
    pub fn resolve_folder(&self, version: &str) -> PathBuf {
        self.folder.join(version.split('/').collect::<PathBuf>())
    }

    /// Release versions precede development versions.
    #[must_use]
    pub fn list(&self) -> Vec<Toolchain> {
        let index = self.read_index();
        let read_names = |folder: &Path, prefix: &str| -> Vec<String> {
            std::fs::read_dir(folder)
                .map(|entries| {
                    entries
                        .filter_map(Result::ok)
                        .filter_map(|entry| {
                            Some(format!("{prefix}{}", entry.file_name().to_str()?))
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let development_folder = self.resolve_folder(ToolchainName::DEVELOPMENT_PREFIX);
        let mut toolchains: Vec<Toolchain> = read_names(&self.folder, "")
            .into_iter()
            .chain(read_names(
                &development_folder,
                ToolchainName::DEVELOPMENT_PREFIX,
            ))
            .filter(|version| Self::verify_version(version).is_ok() && self.has_programs(version))
            .map(|version| {
                let folder = self.resolve_folder(&version);

                Toolchain {
                    last_use: index.toolchains.get(&version).map_or_else(
                        || Self::read_modification_time(&folder),
                        |record| u64::from(record.last_use),
                    ),
                    folder,
                    version,
                }
            })
            .collect();

        toolchains.sort_by(|left, right| {
            match (
                ToolchainName::is_development(&left.version),
                ToolchainName::is_development(&right.version),
            ) {
                (false, false) => ReleaseVersion::compare(&right.version, &left.version),
                (true, true) => left.version.cmp(&right.version),
                (false, true) => std::cmp::Ordering::Less,
                (true, false) => std::cmp::Ordering::Greater,
            }
        });

        toolchains
    }

    pub fn find(
        &self,
        version: &str,
        requirement: Option<&str>,
    ) -> Result<Option<Toolchain>, ToolchainError> {
        let requirement = requirement.map(Self::parse_requirement).transpose()?;
        let toolchains = self.list();

        if let Some(toolchain) = toolchains
            .iter()
            .find(|toolchain| toolchain.version == version)
        {
            return Ok(Some(toolchain.clone()));
        }

        Ok(requirement.and_then(|requirement| {
            toolchains.into_iter().find(|toolchain| {
                Version::parse(&toolchain.version)
                    .is_ok_and(|version| requirement.matches(&version))
            })
        }))
    }

    pub fn find_or_install(
        &self,
        version: &str,
        requirement: Option<&str>,
    ) -> Result<Toolchain, ToolchainError> {
        match self.find(version, requirement)? {
            Some(toolchain) => Ok(toolchain),
            None => self.install(version),
        }
    }

    pub fn fetch_newest_release(&self) -> Result<String, ToolchainError> {
        let folder = self
            .folder
            .join(Self::DOWNLOADS)
            .join(format!("latest-{}", Self::create_temporary_suffix()));
        let release = self.feed.fetch_latest(&Downloader::with_user_agent(
            folder.clone(),
            &self.user_agent,
        ));
        let _ = std::fs::remove_dir_all(&folder);

        Ok(release?.version)
    }

    pub fn meets(version: &str, requirement: &str) -> Result<bool, ToolchainError> {
        let version = Version::parse(version).map_err(|_| ToolchainError::InvalidVersion {
            version: version.to_owned(),
        })?;

        Ok(Self::parse_requirement(requirement)?.matches(&version))
    }

    pub fn install(&self, version: &str) -> Result<Toolchain, ToolchainError> {
        Self::verify_version(version)?;

        let _install = self.lock_install(version)?;

        if let Some(toolchain) = self.find(version, None)? {
            return Ok(toolchain);
        }

        self.remove_incomplete(version)?;

        self.download(version)
    }

    /// Uses matching programs from `programs`, otherwise downloads the release; an incomplete installation is replaced
    /// unless leased.
    pub fn find_or_install_from(
        &self,
        version: &str,
        programs: Option<&Path>,
    ) -> Result<Toolchain, ToolchainError> {
        Self::verify_version(version)?;

        let _install = self.lock_install(version)?;

        if let Some(toolchain) = self.find(version, None)? {
            self.record_use(version)?;

            return Ok(toolchain);
        }

        self.remove_incomplete(version)?;

        let toolchain =
            match programs.filter(|folder| ReleaseArchive::has_programs_of(folder, version)) {
                Some(folder) => self.copy_programs(version, folder)?,
                None => self.download(version)?,
            };

        if !self.has_programs(version) {
            return Err(self.create_incomplete_error(version));
        }

        Ok(toolchain)
    }

    /// Copies into a temporary folder and renames it, so installed programs are never overwritten.
    pub fn install_programs(
        &self,
        version: &str,
        folder: &Path,
    ) -> Result<Toolchain, ToolchainError> {
        Self::verify_version(version)?;

        let _install = self.lock_install(version)?;

        if let Some(toolchain) = self.find(version, None)? {
            return Ok(toolchain);
        }

        self.remove_incomplete(version)?;

        self.copy_programs(version, folder)
    }

    /// The programs must report `version`. Replacement fails while a program of the version runs.
    pub fn replace_programs(
        &self,
        version: &str,
        folder: &Path,
    ) -> Result<Toolchain, ToolchainError> {
        Self::verify_version(version)?;

        if !ReleaseArchive::has_programs_of(folder, version) {
            return Err(ToolchainError::Mismatch {
                version: version.to_owned(),
                folder: folder.to_owned(),
            });
        }

        let _install = self.lock_install(version)?;
        let downloads = self.create_download_folder(version);
        let copy = downloads.join("toolchain");
        let result = ReleaseArchive::copy_programs(folder, &copy)
            .map_err(|source| ToolchainError::Io {
                path: folder.to_owned(),
                source,
            })
            .and_then(|()| self.swap_into_place(version, &copy, &downloads.join("previous")));
        let _ = std::fs::remove_dir_all(&downloads);
        let toolchain = result?;

        self.record_installation(version, None)?;

        Ok(toolchain)
    }

    #[must_use]
    pub fn find_absent_programs(&self, version: &str) -> Vec<PathBuf> {
        ReleaseArchive::find_absent_programs(&self.resolve_folder(version))
    }

    fn has_programs(&self, version: &str) -> bool {
        self.find_absent_programs(version).is_empty()
    }

    fn copy_programs(&self, version: &str, folder: &Path) -> Result<Toolchain, ToolchainError> {
        let downloads = self.create_download_folder(version);
        let copy = downloads.join("toolchain");
        let result = ReleaseArchive::copy_programs(folder, &copy)
            .map_err(|source| ToolchainError::Io {
                path: folder.to_owned(),
                source,
            })
            .and_then(|()| self.move_into_place(version, &copy));
        let _ = std::fs::remove_dir_all(&downloads);
        let toolchain = result?;

        self.record_installation(version, None)?;

        Ok(toolchain)
    }

    fn record_installation(
        &self,
        version: &str,
        sha256: Option<String>,
    ) -> Result<(), ToolchainError> {
        self.update_index(|index| {
            index.toolchains.insert(
                version.to_owned(),
                ToolchainRecord {
                    sha256,
                    last_use: Self::to_index_time(Self::now()),
                },
            );
        })
    }

    fn download(&self, version: &str) -> Result<Toolchain, ToolchainError> {
        if ToolchainName::is_development(version) {
            return Err(ToolchainError::Unbuilt {
                version: version.to_owned(),
                folder: self.resolve_folder(version),
            });
        }

        let downloads = self.create_download_folder(version);
        let downloader = Downloader::with_user_agent(downloads.clone(), &self.user_agent);
        let manifest = self.feed.fetch_release(&downloader, version)?;
        let asset = manifest
            .asset()
            .ok_or_else(|| ToolchainError::MissingTarget {
                version: version.to_owned(),
                target: ReleaseFeed::TARGET.to_owned(),
            })?;
        let archive = downloader.fetch(&asset.url, "", asset.file_name(), &asset.sha256);
        let result = archive
            .map_err(ToolchainError::from)
            .and_then(|archive| self.unpack(version, &archive, &downloads));
        let _ = std::fs::remove_dir_all(&downloads);
        let toolchain = result?;

        self.record_installation(version, Some(asset.sha256.clone()))?;

        Ok(toolchain)
    }

    pub fn acquire_lease(&self, version: &str) -> Result<ToolchainLease, ToolchainError> {
        let create_absent_error = || ToolchainError::Absent {
            version: version.to_owned(),
        };

        if Self::verify_version(version).is_err() {
            return Err(create_absent_error());
        }

        let file = ToolchainLease::open_lock(&self.resolve_lock_path(version))?;

        file.try_lock_shared().map_err(|_| create_absent_error())?;

        if !self.resolve_folder(version).is_dir() {
            return Err(create_absent_error());
        }

        Ok(ToolchainLease { file })
    }

    pub fn remove(&self, version: &str) -> Result<(), ToolchainError> {
        if Self::verify_version(version).is_err() || !self.resolve_folder(version).is_dir() {
            return Err(ToolchainError::Absent {
                version: version.to_owned(),
            });
        }

        let lock = ToolchainLease::open_lock(&self.resolve_lock_path(version))?;

        lock.try_lock().map_err(|_| ToolchainError::InUse {
            version: version.to_owned(),
        })?;

        let folder = self.resolve_folder(version);

        std::fs::remove_dir_all(&folder).map_err(|source| ToolchainError::Io {
            path: folder,
            source,
        })?;

        self.update_index(|index| {
            index.toolchains.remove(version);
        })
    }

    /// A version without a record gets one, so pruning measures from its use rather than its folder's date.
    pub fn record_use(&self, version: &str) -> Result<(), ToolchainError> {
        let now = Self::now();
        let is_recent = self
            .read_index()
            .toolchains
            .get(version)
            .is_some_and(|record| {
                now.saturating_sub(u64::from(record.last_use)) < Self::USE_PRECISION.as_secs()
            });

        if is_recent {
            return Ok(());
        }

        self.update_index(|index| {
            index
                .toolchains
                .entry(version.to_owned())
                .and_modify(|record| record.last_use = Self::to_index_time(now))
                .or_insert_with(|| ToolchainRecord {
                    sha256: None,
                    last_use: Self::to_index_time(now),
                });
        })
    }

    /// Retains the newest release; development builds are removed by their use only.
    pub fn prune(&self, idle_limit: Duration, exceptions: &[String]) -> Vec<String> {
        let limit = Self::now().saturating_sub(idle_limit.as_secs());
        let toolchains = self.list();
        let newest_release = toolchains
            .iter()
            .find(|toolchain| !ToolchainName::is_development(&toolchain.version));
        let removable: Vec<String> = toolchains
            .iter()
            .filter(|toolchain| {
                Some(*toolchain) != newest_release
                    && toolchain.last_use < limit
                    && !exceptions.contains(&toolchain.version)
            })
            .map(|toolchain| toolchain.version.clone())
            .collect();

        removable
            .into_iter()
            .filter(|version| self.remove(version).is_ok())
            .collect()
    }

    fn lock_install(
        &self,
        version: &str,
    ) -> Result<(MutexGuard<'static, ()>, ToolchainLease), ToolchainError> {
        let guard = INSTALLS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let path = self
            .folder
            .join(Self::LOCKS)
            .join(format!("{}.install", Self::to_file_name(version)));
        let file = ToolchainLease::open_lock(&path)?;

        file.lock()
            .map_err(|source| ToolchainError::Io { path, source })?;

        Ok((guard, ToolchainLease { file }))
    }

    fn resolve_lock_path(&self, version: &str) -> PathBuf {
        self.folder
            .join(Self::LOCKS)
            .join(format!("{}.lock", Self::to_file_name(version)))
    }

    /// `dev/main` becomes `dev-main`, which no release version can be.
    fn to_file_name(version: &str) -> String {
        version.replace('/', "-")
    }

    fn create_download_folder(&self, version: &str) -> PathBuf {
        self.folder.join(Self::DOWNLOADS).join(format!(
            "{}-{}",
            Self::to_file_name(version),
            Self::create_temporary_suffix()
        ))
    }

    fn unpack(
        &self,
        version: &str,
        archive: &Path,
        downloads: &Path,
    ) -> Result<Toolchain, ToolchainError> {
        let to_io_error = |path: &Path| {
            let path = path.to_owned();

            move |source| ToolchainError::Io { path, source }
        };
        let unpack_folder = downloads.join("toolchain");

        ReleaseArchive::extract_programs(archive, &unpack_folder).map_err(to_io_error(archive))?;

        self.move_into_place(version, &unpack_folder)
    }

    /// Another process may move its copy into place first; its copy is then used.
    fn move_into_place(&self, version: &str, copy: &Path) -> Result<Toolchain, ToolchainError> {
        let folder = self.resolve_folder(version);
        let to_io_error = |source| ToolchainError::Io {
            path: folder.clone(),
            source,
        };

        if !self.has_programs(version) {
            if let Some(parent) = folder.parent() {
                std::fs::create_dir_all(parent).map_err(to_io_error)?;
            }

            if let Err(source) = std::fs::rename(copy, &folder)
                && !self.has_programs(version)
            {
                return Err(to_io_error(source));
            }
        }

        Ok(self.create_toolchain(version))
    }

    /// The version's lock refuses leases while the folder is swapped.
    fn swap_into_place(
        &self,
        version: &str,
        copy: &Path,
        previous: &Path,
    ) -> Result<Toolchain, ToolchainError> {
        let folder = self.resolve_folder(version);
        let lock = ToolchainLease::open_lock(&self.resolve_lock_path(version))?;
        let to_io_error = |source| ToolchainError::Io {
            path: folder.clone(),
            source,
        };

        lock.try_lock().map_err(|_| ToolchainError::InUse {
            version: version.to_owned(),
        })?;

        if folder.exists() {
            std::fs::rename(&folder, previous).map_err(to_io_error)?;
        } else if let Some(parent) = folder.parent() {
            std::fs::create_dir_all(parent).map_err(to_io_error)?;
        }

        std::fs::rename(copy, &folder).map_err(to_io_error)?;

        Ok(self.create_toolchain(version))
    }

    fn create_toolchain(&self, version: &str) -> Toolchain {
        Toolchain {
            version: version.to_owned(),
            folder: self.resolve_folder(version),
            last_use: Self::now(),
        }
    }

    fn remove_incomplete(&self, version: &str) -> Result<(), ToolchainError> {
        if self.resolve_folder(version).is_dir() {
            self.remove(version)
                .map_err(|_| self.create_incomplete_error(version))?;
        }

        Ok(())
    }

    fn create_incomplete_error(&self, version: &str) -> ToolchainError {
        ToolchainError::Incomplete {
            version: version.to_owned(),
            folder: self.resolve_folder(version),
            programs: self
                .find_absent_programs(version)
                .iter()
                .filter_map(|program| program.file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(", "),
        }
    }

    fn verify_version(version: &str) -> Result<(), ToolchainError> {
        if Version::parse(version).is_ok() || ToolchainName::is_development(version) {
            Ok(())
        } else {
            Err(ToolchainError::InvalidVersion {
                version: version.to_owned(),
            })
        }
    }

    fn parse_requirement(requirement: &str) -> Result<VersionReq, ToolchainError> {
        VersionReq::parse(requirement).map_err(|error| ToolchainError::InvalidRequirement {
            requirement: requirement.to_owned(),
            message: error.to_string(),
        })
    }

    fn read_index(&self) -> ToolchainIndex {
        std::fs::read_to_string(self.folder.join(Self::INDEX))
            .ok()
            .and_then(|text| ToolchainIndex::read(&text))
            .unwrap_or_default()
    }

    fn update_index(&self, change: impl FnOnce(&mut ToolchainIndex)) -> Result<(), ToolchainError> {
        let mut index = self.read_index();

        change(&mut index);

        let text = index.to_json();
        let temporary = self.folder.join(format!(
            "{}.{}",
            Self::INDEX,
            Self::create_temporary_suffix()
        ));
        let to_io_error = |path: &Path| {
            let path = path.to_owned();

            move |source| ToolchainError::Io { path, source }
        };

        std::fs::create_dir_all(&self.folder).map_err(to_io_error(&self.folder))?;
        std::fs::write(&temporary, text).map_err(to_io_error(&temporary))?;

        std::fs::rename(&temporary, self.folder.join(Self::INDEX)).map_err(|error| {
            let _ = std::fs::remove_file(&temporary);

            to_io_error(&self.folder.join(Self::INDEX))(error)
        })
    }

    fn create_temporary_suffix() -> String {
        format!(
            "{}-{}",
            std::process::id(),
            TEMPORARY_FILES.fetch_add(1, Ordering::Relaxed)
        )
    }

    fn read_modification_time(path: &Path) -> u64 {
        std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |time| time.as_secs())
    }

    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs())
    }

    /// `time` as `toolchains.json` writes it, a u32 until 2106.
    fn to_index_time(time: u64) -> u32 {
        u32::try_from(time).unwrap_or(u32::MAX)
    }
}
