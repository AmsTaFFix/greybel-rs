#[cfg(feature = "program")]
mod breakpoints;
#[cfg(feature = "program")]
mod editor;
#[cfg(feature = "program")]
mod program;
pub mod protocol;
#[cfg(feature = "program")]
mod runtime;
#[cfg(all(feature = "program", not(target_family = "wasm")))]
mod runtime_program;
#[cfg(feature = "program")]
mod uri;
#[cfg(feature = "program")]
mod world;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod runtime_provider;
}

#[cfg(feature = "program")]
pub use editor::{EditorHost, SetupError};
#[cfg(feature = "program")]
pub use program::PLAYER_USER;
#[cfg(feature = "program")]
pub use runtime::{Controller, Host, Runtime, Yielder};
#[cfg(all(feature = "program", not(target_family = "wasm")))]
pub use runtime_program::{RuntimeProgram, RuntimeServiceContainer};
#[cfg(not(target_family = "wasm"))]
#[cfg(feature = "program")]
pub use world::tcp::connect_over_tcp;
#[cfg(feature = "program")]
pub use world::{LaunchWorld, WorldFactory, WorldFuture};
