use std::path::{Path, PathBuf};

use greyhack_setup::game::GameLocator;
use greyhack_setup::hook::{HookRelease, MessageHook};
use greyhack_setup::schema::HookReleaseTag;
use greyhack_setup::{
    BepInExSource, Downloader, HookSource, Platform, Setup, SetupError, SetupResult, StatusReport,
};

use crate::protocol::{DoctorFailure, GameChange};

pub(super) struct GameSetup;

impl GameSetup {
    pub(super) fn describe(game: Option<&Path>) -> Result<StatusReport, DoctorFailure> {
        Self::run(game, |_, _| Ok(())).map_err(|error| Self::create_failure(&error))
    }

    pub(super) fn change(
        game: Option<&Path>,
        change: &GameChange,
        progress: &mut dyn FnMut(String),
    ) -> Result<StatusReport, DoctorFailure> {
        Self::run(game, |setup, downloader| match change {
            GameChange::InstallBepInEx { major } => setup
                .install_bepinex(&BepInExSource::Download(*major), progress)
                .map(drop),
            GameChange::InstallBepInExArchive { path } => setup
                .install_bepinex(&BepInExSource::Archive(PathBuf::from(path)), progress)
                .map(drop),
            GameChange::RemoveBepInEx => setup.remove_bepinex(progress),
            GameChange::InstallHook { tag, bepinex } => {
                let tag = match tag {
                    Some(HookReleaseTag::Latest) => None,
                    Some(HookReleaseTag::Exact { name }) => Some(name.clone()),
                    None => Some(MessageHook::release_tag()),
                };
                let release =
                    HookRelease::find(downloader, MessageHook::DEFAULT_REPOSITORY, tag.as_deref())?;

                setup
                    .install_hook(*bepinex, &HookSource::Release(release), progress)
                    .map(drop)
            }
            GameChange::InstallHookAssembly { path, bepinex } => setup
                .install_hook(
                    *bepinex,
                    &HookSource::Assembly(PathBuf::from(path)),
                    progress,
                )
                .map(drop),
            GameChange::RemoveHook => setup.remove_hook(progress),
            GameChange::SetPort { port } => setup.configure_port(u32::from(*port), progress),
            GameChange::SetFeatures { features } => setup.configure_features(features, progress),
            GameChange::RemoveDuplicateSteamApi => setup.remove_duplicate_steam_api(progress),
        })
        .map_err(|error| Self::create_failure(&error))
    }

    fn run(
        game: Option<&Path>,
        change: impl FnOnce(&Setup<'_>, &Downloader) -> SetupResult<()>,
    ) -> SetupResult<StatusReport> {
        let platform = Platform::detect()?;
        let game = GameLocator::new(platform).require(game)?;
        let downloader = Downloader::new(Downloader::resolve_default_cache_folder(platform));
        let setup = Setup::new(game, platform, &downloader);

        change(&setup, &downloader)?;

        Ok(setup.status().create_report(platform))
    }

    fn create_failure(error: &SetupError) -> DoctorFailure {
        DoctorFailure::Failure {
            message: error.to_string(),
        }
    }
}
