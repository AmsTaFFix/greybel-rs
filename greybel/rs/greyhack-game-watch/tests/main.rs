#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod game_watch_client;
}

#[cfg(feature = "game")]
mod game;
mod watch_server;
mod watcher;
