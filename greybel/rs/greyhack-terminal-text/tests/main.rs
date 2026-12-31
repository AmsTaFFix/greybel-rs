#[cfg(feature = "image")]
mod image;
mod plain;
mod render;
mod report;
mod screen;
mod support;
mod view;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod terminal_text_client;
}
