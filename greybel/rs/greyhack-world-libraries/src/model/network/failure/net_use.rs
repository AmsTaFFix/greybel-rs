use greyhack_behaviour::{LanFailure, ServiceId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetUseFailure {
    InvalidAddress,
    UnknownAddress,
    MainRouterDown,
    Lan(LanFailure),
    UnknownComputer,
    MissingPort,
    ClosedPort,
    InvalidLibrary(ServiceId),
    /// Contains the service library name.
    UnexpectedLibrary(String),
}
