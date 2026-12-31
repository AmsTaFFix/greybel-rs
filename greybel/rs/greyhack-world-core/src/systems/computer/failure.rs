use greyhack_behaviour::Refusal;

use crate::{NetCardFailure, UserFailure};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComputerFailure {
    RootOnly,
    /// Root or root-group membership required.
    NoRebootPermission,
    RemoteSafeMode,
    SystemProcess,
    ScriptProcess,
    ForeignProcess {
        pid: i32,
        user: String,
    },
    UnknownUser(String),
    UnknownGroup {
        group: String,
        user: String,
    },
    RootDeletion,
    UndeletableUser,
    User(UserFailure),
    /// Guests cannot change the network.
    GuestUser,
    SmartphoneWifi,
    MissingNetDevice,
    WifiCardsOnly,
    EthernetCardsOnly,
    /// Less than a second since the last switch.
    ReconnectTooSoon,
    /// A rented server's computer only joins its own network.
    RentedComputer,
    /// Disabled for nonpayment.
    DisabledNetwork,
    UnknownWifi {
        bssid: String,
        essid: String,
    },
    OutOfReach,
    IncorrectWifiPassword,
    InvalidAddress,
    InvalidGateway,
    DifferentSubnets,
    NetCard(NetCardFailure),
    Refusal(Refusal),
}
