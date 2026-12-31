pub(crate) mod camera;
pub(crate) mod traffic;

pub use camera::{CameraFeed, CameraNpc};
pub use traffic::{LocatedVehicle, TrafficNet};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TrafficState {
    pub cooldown_deadline: Option<u64>,
    pub located_vehicle: Option<LocatedVehicle>,
}
