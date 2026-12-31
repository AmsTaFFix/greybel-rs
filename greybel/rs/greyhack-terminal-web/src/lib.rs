pub mod protocol;
mod service;
mod terminal;
#[cfg(target_arch = "wasm32")]
mod worker;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    use greybel_io::schema as io;

    pub mod io_provider;
    pub mod terminal_provider;
}

pub use service::TerminalService;
pub use terminal::Terminal;
