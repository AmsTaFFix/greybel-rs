#[cfg(feature = "program")]
mod loopback_server;
#[cfg(feature = "options")]
mod options;
pub mod protocol;
#[cfg(feature = "program")]
mod store;
#[cfg(feature = "host")]
mod world_host;
#[cfg(feature = "program")]
mod world_server_program;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod world_host_provider;
    #[cfg(feature = "program")]
    pub mod world_index;
    #[cfg(feature = "program")]
    pub mod world_list;
    #[cfg(feature = "program")]
    pub mod world_store_provider;
}

#[cfg(feature = "program")]
pub use loopback_server::{LoopbackWorldServer, ServeError};
#[cfg(feature = "options")]
pub use options::ServeOptions;
#[cfg(feature = "host")]
pub use world_host::{WorldGeneration, WorldHost, WorldSource};
#[cfg(feature = "program")]
pub use world_server_program::WorldServerProgram;
