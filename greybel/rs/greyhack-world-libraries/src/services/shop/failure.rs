use greyhack_world_core::FileFailure;
use greyhack_world_economy::PurchaseFailure;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExploitShopFailure {
    InvalidVersion,
    NoResults,
    InvalidPath,
    UnknownComputer,
    NoInternet,
    MissingFolder(String),
    NoCreatePermission { folder: String, name: String },
    UnknownExploit,
    NoBankAccount,
    UnknownBankAccount(String),
    InsufficientFunds,
    File(FileFailure),
}

impl From<PurchaseFailure> for ExploitShopFailure {
    fn from(failure: PurchaseFailure) -> Self {
        match failure {
            PurchaseFailure::NoBankAccount => Self::NoBankAccount,
            PurchaseFailure::UnknownBankAccount(number) => Self::UnknownBankAccount(number),
            PurchaseFailure::InsufficientFunds => Self::InsufficientFunds,
        }
    }
}
