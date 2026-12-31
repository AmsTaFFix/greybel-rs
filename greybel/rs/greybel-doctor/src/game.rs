use greyhack_setup::bepinex::BepInExMajor;
use greyhack_setup::game::{GameLayout, GameLocator, GameProcess, SystemGameProcess};
use greyhack_setup::hook::{HookRelease, MessageHook};
use greyhack_setup::{
    BepInExSource, Downloader, Feature, GameStatus, HookSource, Platform, Readiness, SetupError,
    SetupResult,
};

use crate::hook::{HookCheck, InspectedGame};
use crate::options::DoctorOptions;
use crate::report::{Check, CheckId, CheckState, Fix};

pub trait SetupSource: Send + Sync {
    fn bepinex(&self, major: BepInExMajor) -> BepInExSource;

    fn hook(&self, downloader: &Downloader) -> SetupResult<HookSource>;
}

/// The pinned BepInEx releases and the message hook release of this Greybel.
pub struct DownloadSource;

impl SetupSource for DownloadSource {
    fn bepinex(&self, major: BepInExMajor) -> BepInExSource {
        BepInExSource::Download(major)
    }

    fn hook(&self, downloader: &Downloader) -> SetupResult<HookSource> {
        HookRelease::find(
            downloader,
            MessageHook::DEFAULT_REPOSITORY,
            Some(&MessageHook::release_tag()),
        )
        .map(HookSource::Release)
    }
}

pub struct GameCheck<'a> {
    options: &'a DoctorOptions,
}

impl<'a> GameCheck<'a> {
    const GAME_TITLE: &'static str = "Grey Hack";

    pub const fn new(options: &'a DoctorOptions) -> Self {
        Self { options }
    }

    pub fn locate(options: &DoctorOptions) -> SetupResult<Option<GameLayout>> {
        match &options.game {
            Some(folder) => GameLayout::from_folder(folder).map(Some),
            None => GameLocator::new(options.platform).locate(),
        }
    }

    pub fn check(&self) -> Vec<Check> {
        let game = match Self::locate(self.options) {
            Ok(Some(game)) => game,
            Ok(None) => {
                return vec![
                    Check::new(
                        CheckId::Game,
                        CheckState::Warning,
                        Self::GAME_TITLE,
                        "Grey Hack wasn't found in your Steam libraries.",
                    )
                    .with_manual(format!(
                        "Set {} to Grey Hack's folder, or pass it with --game.",
                        GameLocator::FOLDER_VARIABLE
                    )),
                ];
            }
            Err(error) => {
                return vec![Check::new(
                    CheckId::Game,
                    CheckState::Problem,
                    Self::GAME_TITLE,
                    error.to_string(),
                )];
            }
        };
        let platform = self.options.platform;
        let status = GameStatus::read(&game, platform);
        let is_active = SystemGameProcess.is_active(&game);
        let inspected_game = InspectedGame {
            folder: &status.folder,
            port: status.port,
            is_active,
        };
        let connection = HookCheck::new(
            self.options.hook_port.as_ref(),
            &inspected_game,
            MessageHook::DEFAULT_PORT,
        )
        .check(&inspected_game);
        let mut checks = vec![Self::check_bepinex(&status), Self::check_hook(&status)];

        if platform == Platform::MacOS {
            checks.push(Self::check_steam_api(&status));
        }

        checks.push(Self::check_features(&status));

        if let Some(option) = &status.launch_option {
            checks.push(Self::check_launch_option(
                option,
                connection.state == CheckState::Ok,
            ));
        }

        let has_fixes = checks.iter().any(|check| check.fix.is_some());
        let game_check = if is_active && has_fixes {
            Check::new(
                CheckId::Game,
                CheckState::Warning,
                Self::GAME_TITLE,
                format!(
                    "Grey Hack runs from {}; the fixes below need it closed.",
                    status.folder
                ),
            )
            .with_manual("Close Grey Hack before applying the fixes.")
        } else {
            Check::new(
                CheckId::Game,
                CheckState::Ok,
                Self::GAME_TITLE,
                format!("Grey Hack is in {}.", status.folder),
            )
        };

        checks.insert(0, game_check);
        checks.push(connection);

        checks
    }

    fn check_bepinex(status: &GameStatus) -> Check {
        match &status.bepinex {
            Some(installation) => Check::new(
                CheckId::BepInEx,
                CheckState::Ok,
                "BepInEx",
                format!("{} is installed.", installation.description()),
            ),
            None => Check::new(
                CheckId::BepInEx,
                CheckState::Problem,
                "BepInEx",
                "BepInEx, the mod loader the message hook needs, isn't installed.",
            )
            .with_fix(Fix::InstallBepInEx {
                major: BepInExMajor::Stable.number(),
            }),
        }
    }

    fn check_hook(status: &GameStatus) -> Check {
        let fix = Fix::InstallHook {
            version: MessageHook::VERSION.to_owned(),
        };
        let (state, detail) = match &status.readiness {
            Readiness::NoBepInEx | Readiness::NoHook => (
                CheckState::Problem,
                "The message hook isn't installed.".to_owned(),
            ),
            Readiness::InvalidHook { .. } => (CheckState::Problem, status.readiness_text()),
            Readiness::OtherHookVersion {
                version,
                target_version,
                ..
            } => (
                CheckState::Warning,
                format!(
                    "The message hook is version {version}, and this Greybel uses {target_version}."
                ),
            ),
            Readiness::Ready { port } => {
                return Check::new(
                    CheckId::Hook,
                    CheckState::Ok,
                    "Message hook",
                    format!(
                        "The message hook {} is installed and listens on port {port}.",
                        status
                            .hook_version
                            .as_deref()
                            .unwrap_or(MessageHook::VERSION)
                    ),
                );
            }
        };

        Check::new(CheckId::Hook, state, "Message hook", detail).with_fix(fix)
    }

    fn check_steam_api(status: &GameStatus) -> Check {
        match &status.duplicate_steam_api {
            Some(path) => Check::new(
                CheckId::SteamApi,
                CheckState::Problem,
                "Steam library",
                format!("{path} crashes Grey Hack under BepInEx, as Steam's library is then found twice."),
            )
            .with_fix(Fix::RemoveDuplicateSteamApi),
            None => Check::new(
                CheckId::SteamApi,
                CheckState::Ok,
                "Steam library",
                "The game's folder has no duplicate libsteam_api.dylib.",
            ),
        }
    }

    fn check_features(status: &GameStatus) -> Check {
        if status.features.contains(&Feature::TerminalExtension) {
            return Check::new(
                CheckId::Features,
                CheckState::Ok,
                "Features",
                format!(
                    "The message hook enables {}.",
                    Feature::describe(&status.features)
                ),
            );
        }

        let required_features = status
            .features
            .iter()
            .copied()
            .chain([Feature::TerminalExtension])
            .collect();

        Check::new(
            CheckId::Features,
            CheckState::Warning,
            "Features",
            "The message hook disables the terminal extension, so programs run without greybel:terminal.",
        )
        .with_fix(Fix::SetFeatures {
            features: required_features,
        })
    }

    fn check_launch_option(option: &str, is_hook_connected: bool) -> Check {
        if is_hook_connected {
            return Check::new(
                CheckId::LaunchOption,
                CheckState::Ok,
                "Launch option",
                "Steam starts Grey Hack with BepInEx.",
            );
        }

        Check::new(
            CheckId::LaunchOption,
            CheckState::Unknown,
            "Launch option",
            "Steam starts Grey Hack with BepInEx only with a launch option, which the doctor can't read.",
        )
        .with_manual(format!(
            "In Steam, set Grey Hack's launch option (Properties, Launch Options) to: {option}"
        ))
    }

    pub fn require(options: &DoctorOptions) -> Result<GameLayout, SetupError> {
        Self::locate(options)?.ok_or(SetupError::GameMissing(GameLocator::FOLDER_VARIABLE))
    }
}
