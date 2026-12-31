//! The C ABI the plugin calls; `tests/cs.rs` generates the plugin's `NativeMethods.g.cs` from these files.
//!
//! Every function may be called from any thread. Text is UTF-8 with an explicit length. Event text stays valid until
//! the next `greyhack_browser_next_event` call.

mod functions;
mod types;

pub use functions::*;
pub use types::*;
