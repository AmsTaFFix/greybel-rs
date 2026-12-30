#[cfg(feature = "program")]
mod build;
#[cfg(feature = "program")]
mod builder;
#[cfg(all(feature = "program", not(target_family = "wasm")))]
mod builder_program;
#[cfg(feature = "program")]
mod import;
#[cfg(feature = "program")]
mod observer;
pub mod protocol;
mod source_map_index;
mod stale_output;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    use greybel_source_map as source_map;

    pub mod builder_provider;
    pub mod greybel_build;
}

#[cfg(feature = "program")]
pub use build::BuildRun;
#[cfg(feature = "program")]
pub use builder::{Builder, SetupError};
#[cfg(all(feature = "program", not(target_family = "wasm")))]
pub use builder_program::BuilderProgram;
#[cfg(feature = "program")]
pub use import::ImportRun;
#[cfg(feature = "program")]
pub use observer::DeployObserver;
pub use source_map_index::SourceMapIndex;
pub use stale_output::StaleOutput;
