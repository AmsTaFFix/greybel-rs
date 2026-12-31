use greyhack_world_core::NetworkId;
use greyhack_world_effects::Event;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdminArrival {
    pub network: NetworkId,
}

impl Event for AdminArrival {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdminAbsence {
    pub network: NetworkId,
}

impl Event for AdminAbsence {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NpcJobChange {
    pub network: NetworkId,
}

impl Event for NpcJobChange {}
