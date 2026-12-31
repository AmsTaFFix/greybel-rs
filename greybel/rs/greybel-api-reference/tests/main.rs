mod guide;
mod library;
mod markdown;
mod reference;
mod search;
mod support;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod api_reference_client;
}
