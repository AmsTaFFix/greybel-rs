mod assembly;
pub mod bepinex;
#[cfg(feature = "cli")]
pub mod cli;
mod download;
mod error;
pub mod game;
pub mod hook;
mod platform;
mod setup;
mod status;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod greyhack_setup;
}

pub use self::download::Downloader;
pub use self::error::{SetupError, SetupResult};
pub use self::platform::Platform;
pub use self::setup::{BepInExSource, HookSource, Setup};
pub use self::status::{Feature, GameStatus, Readiness, SetupEvent, StatusReport, types as schema};
