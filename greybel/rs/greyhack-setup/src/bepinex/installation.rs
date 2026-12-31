use super::{BepInExInstallation, BepInExMajor};
use crate::assembly::Assembly;
use crate::game::GameLayout;

impl BepInExInstallation {
    #[must_use]
    pub fn detect(game: &GameLayout) -> Option<Self> {
        let core = game.bepinex_folder().join("core");

        if core.join("BepInEx.Unity.Mono.dll").is_file() {
            return Some(Self {
                major: BepInExMajor::Beta,
                version: Assembly::new(&core.join("BepInEx.Core.dll")).product_version(),
            });
        }

        let stable_core = core.join("BepInEx.dll");

        stable_core.is_file().then(|| Self {
            major: BepInExMajor::Stable,
            version: Assembly::new(&stable_core).product_version(),
        })
    }

    #[must_use]
    pub fn description(&self) -> String {
        let major = self.major.number();

        if self.version.is_empty() {
            format!("BepInEx {major}")
        } else {
            format!("BepInEx {major} ({})", self.version)
        }
    }
}
