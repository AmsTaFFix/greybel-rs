pub mod types;

use greyhack_setup::Feature;
use typecast_core::{Codec, Decode};
use typecast_json::{Json, JsonReader};
pub use types::{Area, Check, CheckId, CheckState, DoctorReport, Fix};

impl DoctorReport {
    pub fn read(text: &str) -> Result<Self, typecast_json::Error> {
        let mut reader = JsonReader::new(text.as_bytes());
        let report = <Self as Decode<Json>>::decode(&mut reader)?;

        reader.verify_end()?;

        Ok(report)
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        String::from_utf8(Json::to_bytes(self).expect("a doctor report encodes"))
            .expect("JSON is UTF-8")
    }

    /// The report's fixes in the order they apply: an update of greybel first, as the fixes after it depend on the
    /// version it installs.
    #[must_use]
    pub fn fixes(&self) -> Vec<&Fix> {
        let mut fixes: Vec<&Fix> = self
            .checks
            .iter()
            .filter_map(|check| check.fix.as_ref())
            .collect();

        fixes.sort_by_key(|fix| !matches!(fix, Fix::UpdateGreybel { .. }));

        fixes
    }

    #[must_use]
    pub fn find_fix(&self, id: &str) -> Option<&Fix> {
        self.checks
            .iter()
            .filter_map(|check| check.fix.as_ref())
            .find(|fix| fix.id() == id)
    }

    #[must_use]
    pub fn find(&self, id: CheckId) -> Option<&Check> {
        self.checks.iter().find(|check| check.id == id)
    }

    #[must_use]
    pub fn count(&self, state: CheckState) -> usize {
        self.checks
            .iter()
            .filter(|check| check.state == state)
            .count()
    }
}

impl Check {
    #[must_use]
    pub fn new(id: CheckId, state: CheckState, title: &str, detail: impl Into<String>) -> Self {
        Self {
            id,
            area: id.area(),
            state,
            title: title.to_owned(),
            detail: detail.into(),
            fix: None,
            manual: None,
        }
    }

    #[must_use]
    pub fn with_fix(mut self, fix: Fix) -> Self {
        self.fix = Some(fix);

        self
    }

    #[must_use]
    pub fn with_manual(mut self, manual: impl Into<String>) -> Self {
        self.manual = Some(manual.into());

        self
    }
}

impl CheckId {
    #[must_use]
    pub const fn area(self) -> Area {
        match self {
            Self::ProgramBlock | Self::Release => Area::Programs,
            Self::Toolchain => Area::Toolchains,
            Self::DataFolder => Area::DataFolder,
            Self::Daemon | Self::DaemonVersion => Area::Daemon,
            Self::Game
            | Self::BepInEx
            | Self::Hook
            | Self::SteamApi
            | Self::Features
            | Self::LaunchOption => Area::Game,
            Self::HookConnection => Area::Hook,
        }
    }
}

impl Area {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Programs => "Programs",
            Self::Toolchains => "Toolchains",
            Self::DataFolder => "Data folder",
            Self::Daemon => "Daemon",
            Self::Game => "Grey Hack",
            Self::Hook => "Message hook",
        }
    }
}

impl CheckState {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warning => "warning",
            Self::Problem => "problem",
            Self::Unknown => "unknown",
        }
    }
}

impl Fix {
    pub const IDS: [&'static str; 8] = [
        "update-greybel",
        "install-toolchain",
        "update-daemon",
        "stop-daemon",
        "install-bepinex",
        "install-hook",
        "remove-duplicate-steam-api",
        "set-features",
    ];

    #[must_use]
    pub const fn id(&self) -> &'static str {
        match self {
            Self::UpdateGreybel { .. } => Self::IDS[0],
            Self::InstallToolchain { .. } => Self::IDS[1],
            Self::UpdateDaemon { .. } => Self::IDS[2],
            Self::StopDaemon { .. } => Self::IDS[3],
            Self::InstallBepInEx { .. } => Self::IDS[4],
            Self::InstallHook { .. } => Self::IDS[5],
            Self::RemoveDuplicateSteamApi => Self::IDS[6],
            Self::SetFeatures { .. } => Self::IDS[7],
        }
    }

    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::UpdateGreybel { version } => {
                format!(
                    "Download greybel {version}, install it in the toolchain store and replace greybel"
                )
            }
            Self::InstallToolchain { version } => {
                format!("Install greybel {version} in the toolchain store")
            }
            Self::UpdateDaemon { version } => {
                format!("Replace the daemon with the daemon of greybel {version}")
            }
            Self::StopDaemon { pid } => {
                format!("Kill greybel-daemon (PID {pid}), which doesn't respond")
            }
            Self::InstallBepInEx { major } => format!("Download and install BepInEx {major}"),
            Self::InstallHook { version } => {
                format!("Download and install the message hook {version}")
            }
            Self::RemoveDuplicateSteamApi => {
                "Remove the duplicate libsteam_api.dylib from the game's folder".to_owned()
            }
            Self::SetFeatures { features } => {
                format!(
                    "Set the message hook's features to {}",
                    Feature::describe(features)
                )
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
