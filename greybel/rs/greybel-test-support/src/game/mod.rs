#[cfg(feature = "game")]
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod game_session;
}

#[cfg(feature = "game")]
mod display;
#[cfg(feature = "game")]
pub mod headless;
#[cfg(feature = "message-hook")]
pub mod message_hook;

#[cfg(feature = "game")]
pub use bindings::game_session::{GameConnection, ProxyConnection};
#[cfg(feature = "game")]
pub use display::GameDisplay;
