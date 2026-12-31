use greybel_terminal_extension::Command;
use serde_json::Value;

mod command_fixture;
pub mod reference;
mod scene;
mod snapshot;
mod transaction;

pub use command_fixture::CommandFixture;
pub use scene::{SceneCommand, SceneFixture, create_region_layout};
pub use snapshot::SnapshotFixture;
pub use transaction::TransactionFixture;

pub fn create_commands(values: &Value) -> Vec<Command> {
    CommandFixture::decode_json(values)
}

pub fn create_command(value: &Value) -> Command {
    CommandFixture::decode_json(value)
}
