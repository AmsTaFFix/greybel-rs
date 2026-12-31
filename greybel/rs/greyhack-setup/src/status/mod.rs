pub mod types;

use std::path::Path;

use typecast_core::Codec;
use typecast_json::Json;
use typedef_core::RecordKey;
pub use types::{
    BepInExInstallation, BepInExMajor, BepInExReleaseLink, Feature, GameStatus, Readiness,
    SetupEvent, StatusReport,
};

use crate::bepinex::{BepInExLauncher, BepInExRelease};
use crate::game::GameLayout;
use crate::hook::{HookConfig, HookInstaller, MessageHook};
use crate::platform::Platform;

impl Feature {
    /// The names as the `Features` setting writes them, separated by `, `, or `none`.
    #[must_use]
    pub fn describe(features: &[Self]) -> String {
        if features.is_empty() {
            return "none".to_owned();
        }

        features
            .iter()
            .map(RecordKey::as_key)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl GameStatus {
    #[must_use]
    pub fn read(game: &GameLayout, platform: Platform) -> Self {
        let bepinex = BepInExInstallation::detect(game);
        let installer = HookInstaller::new(game);
        let hook = installer.current_build();
        let hook_version = hook
            .as_deref()
            .and_then(|name| installer.build_version(name));
        let config = HookConfig::new(game);
        let port = config.port();
        let features = config
            .features()
            .unwrap_or_else(|| MessageHook::DEFAULT_FEATURES.to_vec());
        let launch_option = bepinex
            .as_ref()
            .filter(|_| platform != Platform::Windows)
            .map(|installation| {
                BepInExLauncher::new(game).steam_launch_option(installation.major, platform)
            });
        let steam_api = game.folder().join("libsteam_api.dylib");
        let duplicate_steam_api =
            (bepinex.is_some() && platform == Platform::MacOS && steam_api.is_file())
                .then(|| Self::to_text(&steam_api));
        let readiness = match (&bepinex, &hook) {
            (None, _) => Readiness::NoBepInEx,
            (Some(_), None) => Readiness::NoHook,
            (Some(installation), Some(hook))
                if hook != MessageHook::resolve_assembly_name(installation.major) =>
            {
                Readiness::InvalidHook {
                    hook: hook.clone(),
                    major: installation.major,
                    assembly_name: MessageHook::resolve_assembly_name(installation.major)
                        .to_owned(),
                }
            }
            (Some(_), Some(_)) => match &hook_version {
                Some(version) if version != MessageHook::VERSION => Readiness::OtherHookVersion {
                    version: version.clone(),
                    target_version: MessageHook::VERSION.to_owned(),
                    port: port.unwrap_or(MessageHook::DEFAULT_PORT),
                },
                _ => Readiness::Ready {
                    port: port.unwrap_or(MessageHook::DEFAULT_PORT),
                },
            },
        };

        Self {
            folder: Self::to_text(game.folder()),
            executable: Self::to_text(game.executable()),
            bepinex,
            plugins: installer.assemblies(),
            hook,
            hook_version,
            port,
            features,
            launch_option,
            duplicate_steam_api,
            readiness,
        }
    }

    #[must_use]
    pub fn create_report(&self, platform: Platform) -> StatusReport {
        StatusReport {
            status: self.clone(),
            readiness_text: self.readiness_text(),
            bepinex_releases: BepInExMajor::ALL
                .into_iter()
                .map(|major| {
                    let release = BepInExRelease::select(major, platform);

                    BepInExReleaseLink {
                        major,
                        version: release.version.to_owned(),
                        url: release.url,
                    }
                })
                .collect(),
            hook_release: MessageHook::release_tag(),
            default_port: MessageHook::DEFAULT_PORT,
        }
    }

    #[must_use]
    pub fn readiness_text(&self) -> String {
        match &self.readiness {
            Readiness::NoBepInEx => "Not ready: BepInEx isn't installed.".to_owned(),
            Readiness::NoHook => "Not ready: the message hook isn't installed.".to_owned(),
            Readiness::InvalidHook {
                hook,
                major,
                assembly_name,
            } => format!(
                "Not ready: {hook} is the message hook for another BepInEx version. BepInEx {} needs {assembly_name}.",
                major.number()
            ),
            Readiness::Ready { port } => {
                format!(
                    "Setup is done. The message hook installed in the game listens on port {port}."
                )
            }
            Readiness::OtherHookVersion {
                version,
                target_version,
                port,
            } => format!(
                "The message hook installed in the game listens on port {port}, but it is version {version} and this Greybel uses {target_version}. Install the message hook again to update it."
            ),
        }
    }

    fn to_text(path: &Path) -> String {
        path.display().to_string()
    }
}

impl SetupEvent {
    #[must_use]
    pub fn to_line(&self) -> String {
        String::from_utf8(Json::to_bytes(self).expect("a setup event encodes"))
            .expect("JSON is UTF-8")
    }
}
