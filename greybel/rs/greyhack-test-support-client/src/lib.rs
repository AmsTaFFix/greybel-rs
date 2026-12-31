mod client;
mod error;
pub mod fixtures;
mod options;
pub mod protocol;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod greyhack_test_support_client;
}

pub use client::{ExecutionStep, GuildSetup, TestClient};
pub use error::TestClientError;
pub use options::TestClientOptions;
