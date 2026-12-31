use greyhack_behaviour::{Refusal, Side};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PurchaseFailure {
    NoBankAccount,
    UnknownBankAccount(String),
    InsufficientFunds,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarketFailure {
    UnknownCoin(String),
    Refusal(Refusal),
    MissingRegistration { coin: String, address: String },
    MissingSubwallet(String),
    NoBankAccount,
    InsufficientMoney(i64),
    InsufficientCoins,
    OpenOffer { offer: Side, order: Side },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trade {
    Complete,
    Open,
    Partial,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferFailure {
    UnknownCoin,
    MissingSubwallet(String),
    NoCoins(String),
    InsufficientCoins,
    SaleOfferShortfall,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BankTransferFailure {
    SameAccount,
    UnknownAccount(String),
    WrongPassword,
    InsufficientFunds,
}
