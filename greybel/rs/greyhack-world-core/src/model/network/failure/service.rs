use greyhack_behaviour::{LanFailure, ServiceId};

/// Grey Hack `Networking.CheckServiceOnline`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceFailure {
    NoInternet,
    HostDown,
    MissingService(ServiceId),
    InvalidServicePort,
    MissingPortForward,
    MissingLibrary(ServiceId),
    InvalidLibrary(ServiceId),
    MainRouterDown,
    UnexpectedLibrary(String),
    Lan(LanFailure),
    /// A device between the computer and its main router cannot start
    /// (`Computer.IsOutGoingConnectionOk`).
    RemoteNetworkDown,
}
