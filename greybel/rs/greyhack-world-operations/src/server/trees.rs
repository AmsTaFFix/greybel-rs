use std::collections::HashMap;
use std::rc::Rc;

use greyhack_world_programs::TreeId;
use greyhack_world_programs::protocol::ProgramId;

use super::ConnectionChannel;

#[derive(Default)]
pub(crate) struct TreeIndex {
    connections: HashMap<u32, ConnectionChannel>,
    next_connection: u32,
    next_program: u32,
}

impl TreeIndex {
    pub(crate) fn create_connection_id(&mut self) -> u32 {
        let id = self.next_connection;

        self.next_connection += 1;

        id
    }

    pub(crate) fn add_connection(&mut self, connection: u32, channel: ConnectionChannel) {
        self.connections.insert(connection, channel);
    }

    pub(crate) fn connection_channel(&self, connection: u32) -> Option<ConnectionChannel> {
        self.connections.get(&connection).map(Rc::clone)
    }

    /// Drop the returned channel after releasing the index borrow.
    pub(crate) fn remove_connection(&mut self, connection: u32) -> Option<ConnectionChannel> {
        self.connections.remove(&connection)
    }

    pub(crate) fn add_program(&mut self, _connection: u32) -> Option<(ProgramId, TreeId)> {
        let id = self.next_program;

        self.next_program = self.next_program.checked_add(1)?;

        let program = ProgramId { id };

        Some((program, TreeId::new(id)))
    }

    pub(crate) fn channel(&self, key: TreeId, connection: u32) -> Option<ConnectionChannel> {
        let _ = key;

        self.connection_channel(connection)
    }
}
