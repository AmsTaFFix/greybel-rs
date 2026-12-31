use greyhack_world_effects::BoxFuture;

use crate::{ComputerId, PersonId, Result, WorldRef};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcLookup<'a> {
    Person(PersonId),
    Account { computer: ComputerId, user: &'a str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NpcStatus {
    /// Grey Hack `NpcInfo.IsDead`.
    pub dead: bool,
    pub dead_or_fired: bool,
    /// Grey Hack `Persona.IsLogged`.
    pub online: bool,
    pub at_work: bool,
}

pub trait NpcState {
    /// Implemented by the npcs domain.
    fn find_npc_state<'a>(
        &'a self,
        world: &'a WorldRef,
        lookup: NpcLookup<'a>,
    ) -> BoxFuture<'a, Result<Option<NpcStatus>>>;
}
