mod builder;
#[cfg(feature = "game-tests")]
mod game;
#[cfg(feature = "game")]
mod message_hook;
mod progress;
mod source_map_index;
mod stale_output;
mod support;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod builder_client;
    pub mod runtime_client;
}
