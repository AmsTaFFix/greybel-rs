use greyhack_behaviour::LanFailure;

use crate::StartupFailure;

/// Grey Hack `PlayerUtils.ConnectComputer`, `ConnectComputerLan`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectionFailure {
    UnknownAddress,
    RouterUnavailable,
    MissingPort(u16),
    MissingComputerPort(u16),
    ClosedPort,
    NoMachineBehindPort(u16),
    ServiceNotBehindPort(u16),
    DisabledNetwork,
    /// Startup failures in check order.
    Startup(Vec<StartupFailure>),
    Lan(LanFailure),
}
