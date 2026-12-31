use greyhack_behaviour::AccountRefusal;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileFailure {
    ComputerUnavailable,
    MissingFile(String),
    MissingFolder(String),
    NotAFolder(String),
    InvalidPath,
    NoPermission,
    SystemFile,
    SystemFileTarget(String),
    KindMismatch,
    DiskFull,
    FolderFull,
    TooManyFiles,
    WrongFormat,
    CannotAccess(String),
    CannotRead(String),
    CannotWrite(String),
    CannotReplace(String),
    OverwriteSelf,
    PartialCopy,
    PartialDelete,
    DeletePermission(String),
    FolderReadPermission(String),
}

/// Grey Hack `ComputerIntrinsics.create_user`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UserFailure {
    ReservedRoot,
    ReservedGuest,
    ExistingUser(String),
    TooManyUsers,
}

impl From<AccountRefusal> for UserFailure {
    fn from(refusal: AccountRefusal) -> Self {
        match refusal {
            AccountRefusal::RootExists => Self::ReservedRoot,
            AccountRefusal::ReservedGuest => Self::ReservedGuest,
            AccountRefusal::TooManyUsers => Self::TooManyUsers,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessFailure {
    ComputerUnavailable,
    TooManyTerminals,
    NoRam { remote: bool },
}

/// Grey Hack `NetworkLan.ConnectWifi`, `NetworkLan.ConnectEthernet`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetCardFailure {
    ComputerUnavailable,
    UnknownRouter,
    DisabledHomeNetwork,
    NoRentalHome,
    MissingIsp,
    SelfGateway,
    UnknownGateway(String),
    AddressInUse(String),
    NoWifiCard,
    NoEthernetCard,
}
