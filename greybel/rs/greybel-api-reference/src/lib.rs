mod catalog;
mod code_highlighter;
mod documentation;
mod library;
mod markdown;
pub mod protocol;
mod reference;
mod type_text;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod api_reference_provider;
}

pub use documentation::Documentation;
pub use reference::ApiReference;
