#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LayoutFailure {
    #[error("node {index} hangs under node {parent}, which isn't before it")]
    ParentOrder { index: usize, parent: usize },
    #[error("hub {index} hangs under no device")]
    HubWithoutParent { index: usize },
    #[error("computer {index} hangs under no device")]
    ComputerWithoutParent { index: usize },
    #[error("the first node isn't a router")]
    InvalidFirstNode,
    #[error("no computer is the player's")]
    NoPlayerComputer,
}

#[derive(Debug, thiserror::Error)]
pub enum WorldError {
    #[error("the game crashed")]
    GameCrash,
    #[error(transparent)]
    Database(#[from] turso::Error),
    #[error(transparent)]
    Routine(#[from] greyhack_world_effects::RoutineError),
    #[error(transparent)]
    Event(#[from] greyhack_world_effects::EventError),
    /// Nonempty content must be JSON (`PlayerIntrinsics.include_lib`).
    #[error("malformed library JSON: {0}")]
    MalformedLibrary(String),
    #[error("invalid saved state: {0}")]
    InvalidState(String),
    #[error("invalid network layout: {0}")]
    Layout(LayoutFailure),
}

pub type Result<T, E = WorldError> = std::result::Result<T, E>;
