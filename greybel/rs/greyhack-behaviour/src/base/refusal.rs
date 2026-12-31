use crate::computer::permissions::FileOwnership;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Raised as `<intrinsic>: Invalid arguments`.
    InvalidArguments,
    TooLong(Credential),
    NameTooLong,
    FileOwnershipInvalidName(FileOwnership),
    FileOwnershipNameTooLong(FileOwnership),
    InvalidName(NameKind),
    LongName,
    ContentTooLong,
    InvalidProcessName,
    ProcessNameTooLong,
    ReservedProcessName(String),
    EmptyOrder,
    TooManyOrderCoins,
    OrderPriceTooHigh,
    /// Mail address lacks a name before `@` or exceeds the length limit.
    InvalidMailAddress,
    MailSubjectTooLong,
    MailMessageTooLong,
    InvalidPassword,
    PasswordTooLong,
    InvalidUserCredentials,
    InvalidGroupCredentials,
    InvalidWalletPassword,
    WalletPasswordTooLong,
    InvalidWalletCredentials,
    WalletCredentialsTooLong,
    InvalidSubwalletCredentials,
    SubwalletCredentialsTooLong,
    CtfPasswordTooLong,
    InvalidCtfPassword,
}

impl Refusal {
    #[must_use]
    pub const fn is_runtime_error(&self) -> bool {
        matches!(
            self,
            Self::InvalidArguments
                | Self::TooLong(_)
                | Self::NameTooLong
                | Self::FileOwnershipInvalidName(_)
                | Self::FileOwnershipNameTooLong(_)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credential {
    UserName,
    Password,
    GroupName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameKind {
    File,
    Folder,
    New,
}

pub type RuleResult = Result<(), Refusal>;
