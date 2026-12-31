mod daemon;
#[cfg(windows)]
mod download_mark;
#[cfg(target_os = "macos")]
mod gatekeeper;
#[cfg(windows)]
mod handle_inheritance;
mod lock;
mod older_daemon;
mod program;
mod relay;
mod service;
mod service_shutdown;
mod start;
mod support;
mod toolchain;
mod update;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod builder_client;
}
