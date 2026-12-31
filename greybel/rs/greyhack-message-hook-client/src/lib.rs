//! ```no_run
//! # async fn run() -> Result<(), greyhack_message_hook_client::ClientError> {
//! use greyhack_message_hook_client::{Client, ClientOptions};
//!
//! let client = Client::connect(ClientOptions::default()).await?;
//! let status = client.health_check().await?;
//! println!("plugin {}", status.plugin_version);
//! client.shutdown().await;
//! # Ok(())
//! # }
//! ```

pub mod protocol;

#[cfg(feature = "client")]
mod client;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod greyhack_client;
    pub mod greyhack_provider;
    pub mod message_hook;
}

#[cfg(feature = "client")]
pub use client::{
    CaptureOptions, Client, ClientError, ClientOptions, Context, ContextOptions, DeployEnd,
    DeployEvent, Deployment, Evaluation, Filter, HookConnection, HookUnreachable, RuntimeState,
    Subscription, TerminalKeyState,
};
pub use protocol::{
    Breakpoint, DebugEntry, DebugFrame, DebugValue, GreybelNotification, LineProfileEntry, Payload,
    ProfileEntry, StackItem, StepMode,
};
