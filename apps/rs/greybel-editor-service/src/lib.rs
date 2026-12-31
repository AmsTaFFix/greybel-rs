pub mod api;
pub mod config;
pub mod endpoints;
pub mod store;
pub mod workspace;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod editor_service;
    pub mod endpoints;
}
