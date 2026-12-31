use std::cmp::Ordering;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

mod types;

use greyhack_setup::{Downloader, SetupError, SetupResult};
use typecast_core::{Codec, ValidatedDecode};
use typecast_json::{Json, JsonReader};
use typedef_core::Validation;
pub use types::{ReleaseAsset, ReleaseManifest};

#[derive(Debug, Clone)]
pub struct ReleaseFeed {
    url: String,
}

pub struct ReleaseVersion;

pub struct ReleaseArchive;

impl ReleaseFeed {
    /// A Rust target triple, such as `aarch64-apple-darwin`.
    pub const TARGET: &'static str = env!("GREYBEL_TARGET");
    const URL: &'static str = greybel_endpoints::RELEASE_FEED;
    /// Lets the integration tests point debug builds at a local feed; release builds always use [`Self::URL`].
    #[cfg(debug_assertions)]
    const URL_VARIABLE: &'static str = "GREYBEL_TEST_RELEASE_FEED";

    #[must_use]
    pub fn new() -> Self {
        #[cfg(debug_assertions)]
        if let Some(url) = std::env::var(Self::URL_VARIABLE)
            .ok()
            .filter(|url| !url.is_empty())
        {
            return Self::from_url(&url);
        }

        Self::from_url(Self::URL)
    }

    #[must_use]
    pub fn from_url(url: &str) -> Self {
        Self {
            url: url.trim_end_matches('/').to_owned(),
        }
    }

    pub fn fetch_latest(&self, downloader: &Downloader) -> SetupResult<ReleaseManifest> {
        Self::fetch_manifest(downloader, &format!("{}/latest.json", self.url))
    }

    /// Releases published before versions had a `release.json` use `latest.json`.
    pub fn fetch_release(
        &self,
        downloader: &Downloader,
        version: &str,
    ) -> SetupResult<ReleaseManifest> {
        let url = format!("{}/{version}/release.json", self.url);

        match Self::fetch_manifest(downloader, &url) {
            Err(SetupError::DownloadStatus {
                status: 403 | 404, ..
            }) => {
                let latest = self.fetch_latest(downloader)?;

                if latest.version == version {
                    Ok(latest)
                } else {
                    Err(SetupError::DownloadStatus { url, status: 404 })
                }
            }
            result => result,
        }
    }

    fn fetch_manifest(downloader: &Downloader, url: &str) -> SetupResult<ReleaseManifest> {
        let text = downloader.read_text(url)?;

        ReleaseManifest::read(&text).map_err(|error| SetupError::Download {
            url: url.to_owned(),
            message: format!("it isn't a release description: {error}"),
        })
    }
}

impl Default for ReleaseFeed {
    fn default() -> Self {
        Self::new()
    }
}

impl ReleaseManifest {
    pub fn read(text: &str) -> Result<Self, typecast_json::Error> {
        let mut reader = JsonReader::new(text.as_bytes()).with_validation(true);
        let manifest = Self::decode_with_validation(&mut reader, &Validation::Any)?;

        reader.verify_end()?;

        Ok(manifest)
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        String::from_utf8(Json::to_bytes(self).expect("a release manifest encodes"))
            .expect("JSON is UTF-8")
    }

    #[must_use]
    pub fn is_newer_than(&self, version: &str) -> bool {
        ReleaseVersion::compare(&self.version, version) == Ordering::Greater
    }

    #[must_use]
    pub fn asset(&self) -> Option<&ReleaseAsset> {
        self.assets.get(ReleaseFeed::TARGET)
    }
}

impl ReleaseAsset {
    #[must_use]
    pub fn file_name(&self) -> &str {
        self.url.rsplit('/').next().unwrap_or("greybel-archive")
    }
}

impl ReleaseVersion {
    /// greybel-cli's version, including in development builds.
    pub const CURRENT: &'static str = env!("GREYBEL_RELEASE_VERSION");

    #[must_use]
    pub fn compare(left: &str, right: &str) -> Ordering {
        let parse = |version: &str| {
            let (numbers, suffix) = version.trim_start_matches('v').split_once('-').map_or(
                (version.trim_start_matches('v'), None),
                |(numbers, suffix)| (numbers, Some(suffix.to_owned())),
            );
            let numbers: Vec<u64> = numbers
                .split('.')
                .map(|number| number.parse().unwrap_or(0))
                .collect();

            (numbers, suffix)
        };
        let (left_numbers, left_suffix) = parse(left);
        let (right_numbers, right_suffix) = parse(right);

        left_numbers
            .cmp(&right_numbers)
            .then_with(|| match (left_suffix, right_suffix) {
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (left, right) => left.cmp(&right),
            })
    }
}

impl ReleaseArchive {
    pub const PROGRAM: &'static str = if cfg!(windows) {
        "greybel.exe"
    } else {
        "greybel"
    };
    pub const PROGRAMS: [&'static str; 8] = [
        "greybel",
        "greybel-daemon",
        "greybel-runtime",
        "greybel-builder",
        "greybel-doctor",
        "greyhack-world-server",
        "greyhack-game-watch",
        "greybel-lsp",
    ];
    const VERSION_TIMEOUT: Duration = Duration::from_secs(10);

    #[must_use]
    pub fn resolve_program_path(folder: &Path, name: &str) -> PathBuf {
        folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    }

    #[must_use]
    pub fn find_absent_programs(folder: &Path) -> Vec<PathBuf> {
        Self::PROGRAMS
            .into_iter()
            .map(|name| Self::resolve_program_path(folder, name))
            .filter(|program| !program.is_file())
            .collect()
    }

    /// Each program must print `<name> <version>` for `--version`.
    #[must_use]
    pub fn has_programs_of(folder: &Path, version: &str) -> bool {
        let children: Vec<_> = Self::PROGRAMS
            .into_iter()
            .map(|name| {
                let child = Command::new(Self::resolve_program_path(folder, name))
                    .arg("--version")
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn();

                (name, child)
            })
            .collect();
        let deadline = Instant::now() + Self::VERSION_TIMEOUT;
        // Every child is waited for, so none outlives the check.
        let matches: Vec<bool> = children
            .into_iter()
            .map(|(name, child)| {
                child.is_ok_and(|child| {
                    Self::read_version(child, deadline)
                        .is_some_and(|output| output.trim() == format!("{name} {version}"))
                })
            })
            .collect();

        matches.into_iter().all(|is_match| is_match)
    }

    /// The caller supplies a new `target`, so no program is overwritten.
    pub fn copy_programs(source: &Path, target: &Path) -> io::Result<()> {
        std::fs::create_dir_all(target)?;

        for name in Self::PROGRAMS {
            let program = Self::resolve_program_path(target, name);

            std::fs::copy(Self::resolve_program_path(source, name), &program)?;
            Self::make_executable(&program)?;
        }

        Ok(())
    }

    fn read_version(mut child: Child, deadline: Instant) -> Option<String> {
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();

                    return None;
                }
            }
        }

        let mut output = String::new();

        child.stdout.take()?.read_to_string(&mut output).ok()?;

        Some(output)
    }

    pub fn extract_programs(archive: &Path, folder: &Path) -> io::Result<()> {
        std::fs::create_dir_all(folder)?;

        let write = |name: &std::ffi::OsStr, entry: &mut dyn io::Read| -> io::Result<()> {
            if Self::is_program(name) {
                let program = folder.join(name);

                io::copy(entry, &mut File::create(&program)?)?;
                Self::make_executable(&program)?;
            }

            Ok(())
        };

        if archive
            .extension()
            .is_some_and(|extension| extension == "zip")
        {
            let mut zip = zip::ZipArchive::new(File::open(archive)?).map_err(io::Error::other)?;

            for index in 0..zip.len() {
                let mut entry = zip.by_index(index).map_err(io::Error::other)?;

                if let Some(name) = entry
                    .enclosed_name()
                    .and_then(|path| path.file_name().map(ToOwned::to_owned))
                {
                    write(&name, &mut entry)?;
                }
            }
        } else {
            let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(File::open(archive)?));

            for entry in tar.entries()? {
                let mut entry = entry?;
                let name = entry.path()?.file_name().map(ToOwned::to_owned);

                if let Some(name) = name {
                    write(&name, &mut entry)?;
                }
            }
        }

        let absent = Self::find_absent_programs(folder);

        if absent.is_empty() {
            Ok(())
        } else {
            Err(Self::create_absent_program_error(&absent))
        }
    }

    fn is_program(name: &std::ffi::OsStr) -> bool {
        Self::PROGRAMS.iter().any(|program| {
            name.to_str() == Some(&format!("{program}{}", std::env::consts::EXE_SUFFIX))
        })
    }

    fn create_absent_program_error(programs: &[PathBuf]) -> io::Error {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "the archive lacks {}",
                programs
                    .iter()
                    .filter_map(|program| program.file_name())
                    .map(|name| name.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        )
    }

    #[cfg(unix)]
    fn make_executable(program: &Path) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;

        std::fs::set_permissions(program, std::fs::Permissions::from_mode(0o755))
    }

    #[cfg(not(unix))]
    #[expect(clippy::unnecessary_wraps, reason = "matches the Unix version")]
    fn make_executable(_program: &Path) -> io::Result<()> {
        Ok(())
    }
}
