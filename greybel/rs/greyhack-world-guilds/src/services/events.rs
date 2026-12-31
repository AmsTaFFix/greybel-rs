use greyhack_world_core::ComputerId;
use greyhack_world_effects::Event;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloodClearance {
    pub computer: ComputerId,
}

impl Event for FloodClearance {}
