use super::{ConnectionFailure, ServiceFailure};

/// Grey Hack `PlayerUtils.ConnectToService`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginFailure {
    InvalidService,
    Connection(ConnectionFailure),
    Service(ServiceFailure),
    IncorrectPassword,
    /// The account NPC is dead or fired (`Computer.ValidateUserPass`).
    AccountInactive,
}
