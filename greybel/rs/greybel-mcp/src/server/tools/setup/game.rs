use std::path::Path;

use greyhack_setup::bepinex::BepInExMajor;
use greyhack_setup::game::{GameLayout, GameLocator};
use greyhack_setup::hook::{HookRelease, MessageHook};
use greyhack_setup::{
    BepInExSource, Downloader, GameStatus, HookSource, Platform, Setup, SetupError,
};
use typecast_core::Codec;
use typecast_json::Json;

use super::{GameRequest, SetupAction, SetupToolError};

pub struct GameTarget {
    platform: Platform,
    layout: GameLayout,
}

impl GameTarget {
    pub fn locate(game: Option<&str>) -> Result<Self, SetupError> {
        let platform = Platform::detect()?;
        let layout = GameLocator::new(platform).require(game.map(Path::new))?;

        Ok(Self { platform, layout })
    }

    fn read_status(&self) -> serde_json::Value {
        let report = GameStatus::read(&self.layout, self.platform).create_report(self.platform);
        let text = Json::to_bytes(&report).unwrap_or_default();

        serde_json::from_slice(&text).unwrap_or_default()
    }

    pub fn apply(&self, request: &GameRequest) -> Result<String, SetupToolError> {
        let downloader = Downloader::new(Downloader::resolve_default_cache_folder(self.platform));
        let setup = Setup::new(self.layout.clone(), self.platform, &downloader);
        let major = Self::parse_bepinex_major(request.bepinex)?;
        let mut lines = Vec::new();
        let mut record_progress = |line: String| lines.push(line);

        match request.action {
            SetupAction::InstallBepinex => {
                let major = major.ok_or(SetupToolError::MissingBepInEx {
                    action: "install_bepinex",
                })?;

                setup.install_bepinex(&BepInExSource::Download(major), &mut record_progress)?;
            }
            SetupAction::RemoveBepinex => setup.remove_bepinex(&mut record_progress)?,
            SetupAction::InstallHook => {
                let release = HookRelease::find(
                    &downloader,
                    MessageHook::DEFAULT_REPOSITORY,
                    Some(&MessageHook::release_tag()),
                )?;

                setup.install_hook(major, &HookSource::Release(release), &mut record_progress)?;
            }
            SetupAction::RemoveHook => setup.remove_hook(&mut record_progress)?,
            SetupAction::SetPort => {
                let port = request
                    .port
                    .filter(|&port| port != 0)
                    .ok_or(SetupToolError::MissingPort)?;

                setup.configure_port(u32::from(port), &mut record_progress)?;
            }
            SetupAction::SetFeatures => {
                let features = request
                    .features
                    .as_deref()
                    .ok_or(SetupToolError::MissingFeatures)?
                    .iter()
                    .copied()
                    .map(greyhack_setup::Feature::from)
                    .collect::<Vec<_>>();

                setup.configure_features(&features, &mut record_progress)?;
            }
            SetupAction::RemoveDuplicateSteamApi => {
                setup.remove_duplicate_steam_api(&mut record_progress)?
            }
        }

        lines.push(serde_json::to_string_pretty(&self.read_status()).unwrap_or_default());

        Ok(lines.join("\n"))
    }

    fn parse_bepinex_major(number: Option<u8>) -> Result<Option<BepInExMajor>, SetupToolError> {
        number
            .map(|number| {
                BepInExMajor::from_number(number).ok_or(SetupToolError::UnknownBepInEx(number))
            })
            .transpose()
    }
}
