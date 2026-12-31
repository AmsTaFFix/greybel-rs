mod installation;
mod installer;
mod launcher;
mod release;

pub use self::installer::BepInExInstaller;
pub use self::launcher::BepInExLauncher;
pub use self::release::BepInExRelease;
pub use crate::status::{BepInExInstallation, BepInExMajor};

impl BepInExMajor {
    pub const ALL: [Self; 2] = [Self::Stable, Self::Beta];

    #[must_use]
    pub fn number(self) -> u8 {
        match self {
            Self::Stable => 5,
            Self::Beta => 6,
        }
    }

    #[must_use]
    pub fn from_number(number: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|major| major.number() == number)
    }

    pub fn parse_number(text: &str) -> Result<Self, String> {
        text.parse()
            .ok()
            .and_then(Self::from_number)
            .ok_or_else(|| "must be 5 or 6".to_owned())
    }
}
