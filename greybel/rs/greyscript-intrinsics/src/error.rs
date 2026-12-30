use greybel_interpreter::{NativeError, RuntimeErrorKind};

use crate::protocol::{Failure, ScriptFailure};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IntrinsicError {
    #[error(transparent)]
    MiniScript(#[from] greybel_ms_intrinsics::IntrinsicError),
    #[error("char: invalid char code.")]
    InvalidChar,
    #[error("code: empty string")]
    EmptyCode,
    #[error("code: invalid char code.")]
    InvalidCode,
    #[error("join: string too large")]
    JoinSizeLimit,
    #[error("join: delimiter too large")]
    JoinDelimiterSizeLimit,
    #[error("push: Unable to stack to itself")]
    PushSelf,
    #[error("{0}: This object does not allow the use of this method")]
    GameObject(&'static str),
    #[error("push: value cannot be null.")]
    PushNull,
    #[error("range() \"from\" and \"to\" parameters cannot be null")]
    RangeNull,
    #[error(
        "invalid replace invocation: replace must be called from the string itself, for example: {0}.replace"
    )]
    ReplaceOnString(String),
    #[error("wait: time must have a value between 0.01 and 300")]
    WaitOutOfRange,
    #[error("{0}: Invalid arguments")]
    InvalidArguments(&'static str),
    #[error("the game world is not set up")]
    NoGame,
    #[error("the game server is unreachable: {0}")]
    GameServer(duplex_transport::Error<ScriptFailure>),
    #[error("the game server failed unexpectedly: {0:?}")]
    UnexpectedFailure(ScriptFailure),
    #[error("{intrinsic}: refused with a failure it can't return: {failure:?}")]
    UnreturnedRefusal {
        intrinsic: &'static str,
        failure: Failure,
    },
    #[error("the SSH script runner is unavailable")]
    NoChildRunner,
    #[error("{}", RuntimeErrorKind::GameCrash)]
    GameCrash,
    #[error("get_abs_path: path too large")]
    PathSizeLimit,
    #[error("get_abs_path: basePath too large")]
    BasePathSizeLimit,
    #[error("You must wait 0.1 seconds before you can launch clear_screen again")]
    ClearScreenCooldown,
    #[error("{0} cannot exceed the 15 character limit.")]
    LengthLimit(&'static str),
    #[error("{0}: name cannot exceed the 128 character limit.")]
    NameLengthLimit(&'static str),
    #[error("{0}: path too large")]
    TooManyFolders(&'static str),
    #[error("Only alphanumeric characters are allowed for owner names.")]
    InvalidOwner,
    #[error("Owner cannot exceed the 15 character limit.")]
    OwnerLengthLimit,
    #[error("Only alphanumeric characters are allowed for group names.")]
    InvalidGroup,
    #[error("Group name cannot exceed the 15 character limit.")]
    GroupLengthLimit,
    #[error("{0}")]
    Message(&'static str),
    #[error("wifi_networks: wifi card is disabled")]
    WifiCardInactive,
    #[error("{0}: unable to use this method in encryption configuration")]
    LoginEncryption(&'static str),
    #[error("{0}: No internet connection")]
    NoConnection(&'static str),
    #[error("{0}: No internet access.")]
    NoAccess(&'static str),
    #[error("{0}: Invalid regex option")]
    InvalidRegexOption(&'static str),
    #[error("{0}: operation timeout")]
    RegexTimeout(&'static str),
    #[error("{0}")]
    InvalidPattern(String),
    #[error("Type Error: '{0}' pattern can't be empty or null")]
    EmptyPattern(&'static str),
    #[error("Type Error: '{0}' requires string")]
    RequiresString(&'static str),
    #[error(transparent)]
    Gui(#[from] crate::game::GuiError),
}

impl NativeError for IntrinsicError {
    fn is_returned(&self) -> bool {
        match self {
            Self::InvalidArguments(_)
            | Self::LengthLimit(_)
            | Self::NameLengthLimit(_)
            | Self::TooManyFolders(_)
            | Self::PathSizeLimit
            | Self::BasePathSizeLimit
            | Self::InvalidOwner
            | Self::OwnerLengthLimit
            | Self::InvalidGroup
            | Self::GroupLengthLimit
            | Self::NoAccess(_)
            | Self::WifiCardInactive
            | Self::InvalidPattern(_) => true,
            Self::NoConnection(intrinsic) => *intrinsic != "connect_service",
            Self::InvalidRegexOption(intrinsic) => *intrinsic != "is_match",
            _ => false,
        }
    }
}
