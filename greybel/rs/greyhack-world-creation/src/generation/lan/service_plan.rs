use greyhack_behaviour::ServiceId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServicePlan {
    pub service: ServiceId,
    pub port: u16,
    pub closed: bool,
}
