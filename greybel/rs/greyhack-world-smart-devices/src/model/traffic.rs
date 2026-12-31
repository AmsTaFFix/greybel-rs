use greyhack_world_core::{NetworkId, PersonId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrafficNet {
    pub credentials: Option<PersonId>,
    pub override_enabled_flag: bool,
    pub override_used_flag: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocatedVehicle {
    pub driver: PersonId,
    pub police: NetworkId,
}
