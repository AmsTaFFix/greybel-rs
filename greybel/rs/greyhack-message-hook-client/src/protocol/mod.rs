mod context;
mod payload;
mod recipient;
mod window;

pub use context::{
    Breakpoint, DebugEntry, DebugFrame, DebugValue, LineProfileEntry, ProfileEntry, StackItem,
    StepMode,
};
pub use payload::Payload;
use typedef_core::{Metadata, Tag};
pub use window::WindowPidKind;

pub mod greyhack {
    pub use crate::bindings::greyhack_client::*;
}

#[cfg(feature = "provider")]
pub mod provider {
    pub use crate::bindings::greyhack_provider::*;
}

pub use greyhack::{DEFAULT_PORT, GreybelNotification};

pub const DEFAULT_HOST: &str = "127.0.0.1";

pub const PLUGIN_VERSION: &str = env!("MESSAGE_HOOK_VERSION");
pub const PROFILE_CAPABILITY_VERSION: i32 = 1;
pub const GAME_VERSION_TAG: &str = "game_version";
pub const PID_TAG: &str = "pid";

#[must_use]
pub fn read_game_version() -> &'static str {
    Tag::find(<greyhack::GreyHack as Metadata>::TAGS, GAME_VERSION_TAG)
        .and_then(Tag::text)
        .unwrap_or_default()
}
