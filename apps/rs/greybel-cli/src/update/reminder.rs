use std::io::IsTerminal;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use greybel_toolchain::{ReleaseFeed, ReleaseVersion, ToolchainName};
use greyhack_setup::{Downloader, Platform};

use super::CurrentRelease;
use super::check_record::UpdateCheckRecord;

pub struct UpdateReminder {
    file: PathBuf,
}

impl UpdateReminder {
    pub const DISABLE_VARIABLE: &'static str = "GREYBEL_NO_UPDATE_CHECK";
    const INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

    pub fn new() -> Option<Self> {
        if std::env::var_os(Self::DISABLE_VARIABLE).is_some_and(|value| !value.is_empty())
            || !std::io::stderr().is_terminal()
            || ToolchainName::is_development(ToolchainName::current())
        {
            return None;
        }

        let folder = Platform::detect().ok()?.cache_folder()?;

        Some(Self {
            file: folder.join("greybel").join("update-check.json"),
        })
    }

    pub fn refresh(&self) {
        let record = self.read();
        let timestamp = Self::unix_timestamp();

        if timestamp.saturating_sub(u64::from(record.last_check)) < Self::INTERVAL.as_secs() {
            return;
        }

        let file = self.file.clone();

        std::thread::spawn(move || {
            let downloader =
                Downloader::with_user_agent(std::env::temp_dir(), CurrentRelease::USER_AGENT);
            let version = ReleaseFeed::new()
                .fetch_latest(&downloader)
                .ok()
                .map(|release| release.version);
            let record = UpdateCheckRecord {
                last_check: u32::try_from(timestamp).unwrap_or(u32::MAX),
                version,
            };

            if let Some(folder) = file.parent()
                && std::fs::create_dir_all(folder).is_ok()
            {
                let _ = std::fs::write(&file, record.to_json());
            }
        });
    }

    pub fn notice(&self) -> Option<String> {
        let version = self.read().version?;

        (ReleaseVersion::compare(&version, CurrentRelease::VERSION) == std::cmp::Ordering::Greater)
            .then(|| {
                format!(
                    "greybel {version} is available (this is {}): run `greybel doctor --fix update-greybel`.",
                    CurrentRelease::VERSION
                )
            })
    }

    fn read(&self) -> UpdateCheckRecord {
        std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|text| UpdateCheckRecord::read(&text))
            .unwrap_or_default()
    }

    fn unix_timestamp() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs())
    }
}
