use greyhack_behaviour::NetworkKind;
use greyhack_world_missions::MissionPlacement;

use super::DevicePlan;
use crate::ForwardLayout;

/// Devices in main-router-first order.
#[derive(Debug, Clone, PartialEq)]
pub struct LanPlan {
    pub kind: NetworkKind,
    pub devices: Vec<DevicePlan>,
    pub forwards: Vec<ForwardLayout>,
    pub mission: Option<MissionPlacement>,
}
