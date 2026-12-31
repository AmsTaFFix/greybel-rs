use greyhack_world_core::{ComputerId, TraceKind};
use greyhack_world_effects::Event;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrikeEvent {
    pub computer: ComputerId,
    pub trace: TraceKind,
    pub strikes: u8,
}

impl Event for StrikeEvent {}
