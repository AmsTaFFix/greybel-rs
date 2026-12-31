mod game_link;
mod game_watch_program;
mod watch_server;

#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod game_watch_provider;
}

pub mod protocol {
    pub use crate::bindings::game_watch_provider::*;
}

pub use game_watch_program::GameWatchProgram;
pub use watch_server::{ServeError, WatchServer};
