use greyhack_behaviour::DeviceKind;

use super::ServicePlan;

#[derive(Debug, Clone, PartialEq)]
pub struct ComputerPlan {
    pub kind: DeviceKind,
    pub local_ip: String,
    /// Empty while awaiting a router; `0.0.0.0` for a private-subnet gateway with no planned router.
    pub gateway: String,
    pub services: Vec<ServicePlan>,
}
