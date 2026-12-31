use greyhack_behaviour::PassiveStage;
use greyhack_world_core::{ComputerId, PersonId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TraceId(pub(crate) u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveTrace {
    pub id: TraceId,
    pub computer: ComputerId,
    pub admin: PersonId,
    pub terminal: u64,
    pub end_time: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PassiveState {
    pub is_active: bool,
    pub stage: PassiveStage,
    pub source_ip: String,
    pub target_ip: String,
    pub origin: Option<ComputerId>,
}
