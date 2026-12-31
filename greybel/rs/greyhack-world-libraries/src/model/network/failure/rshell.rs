use greyhack_world_core::ServiceFailure;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RshellFailure {
    UnknownAddress,
    MissingServer,
    Service(ServiceFailure),
    Limit,
}
