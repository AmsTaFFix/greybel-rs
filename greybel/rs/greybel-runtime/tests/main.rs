mod clear_screen;
mod deploy;
#[cfg(feature = "game-tests")]
mod game;
mod host;
mod library;
#[cfg(feature = "game")]
mod message_hook;
mod runtime;
mod script_gui;
mod support;
mod termbase_minor;
mod terminal_extension;
mod time;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod minors;
    pub mod runtime_client;
}
