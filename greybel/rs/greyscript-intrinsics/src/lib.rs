mod error;
mod game;
mod natives;
pub mod protocol;
pub mod regex;
mod runtime;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod world_client;
}

pub use error::IntrinsicError;
pub use game::{GAME_API, Game, Session};
pub use natives::API;
pub use runtime::{
    ChildRunner, GreyHackError, GreyHackInterpreter, ProgramBinary, ServerConnection,
    SingleSourceProvider,
};
