use greyhack_behaviour::ServiceId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PoolService {
    pub service: ServiceId,
    pub chance: u8,
    pub closed: bool,
}
