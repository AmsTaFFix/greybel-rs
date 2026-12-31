use greyhack_behaviour::Refusal;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EconomyFailure {
    NoInternet,
    ComputerUnavailable,
    UnknownCoin(String),
    IncorrectCredentials,
    NoCoin,
    NoBankAccount,
    DuplicateWalletUser,
    DuplicatePlayerWallet,
    UnknownWallet,
    NotOwner,
    PasswordResetTooSoon,
    DuplicateSubwallet,
    IncorrectPin,
    TooManySubwallets,
    UnknownAddress(String),
    RewardTooHigh,
    RewardTooLow,
    CycleTooLong,
    CycleTooShort,
    Refusal(Refusal),
}
