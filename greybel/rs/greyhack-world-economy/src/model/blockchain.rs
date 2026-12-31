use greyhack_behaviour::{
    GAME_ACCOUNT, MAX_BANK_TRANSACTIONS, Side, SubscriptionKind, verify_password,
};
use greyhack_world_core::CoinId;

use crate::WalletId;

/// Mirrored from another world without its numeric IDs.
#[derive(Debug, Clone, Default)]
pub struct EconomyLayout {
    pub banks: Vec<BankLayout>,
    pub subscriptions: Vec<BankSubscription>,
    pub coins: Vec<CoinLayout>,
    pub wallets: Vec<WalletLayout>,
    pub offers: Vec<OfferLayout>,
}

/// The password registry requires the plaintext password.
#[derive(Debug, Clone)]
pub struct BankLayout {
    pub number: String,
    pub password: String,
    pub money: f64,
}

#[derive(Debug, Clone)]
pub struct CoinLayout {
    pub name: String,
    pub creator_user: String,
    pub creator_password: String,
    pub address: String,
    pub cycle_hours: f64,
    pub reward: f64,
    pub mined_coins: f64,
    pub max_supply: f64,
    pub price: f64,
    pub prices: Vec<PriceRecord>,
}

#[derive(Debug, Clone)]
pub struct WalletLayout {
    pub user: String,
    pub password: String,
    pub pin: String,
    pub bank: String,
    pub subwallets: Vec<SubWalletLayout>,
}

#[derive(Debug, Clone)]
pub struct SubWalletLayout {
    pub coin: String,
    pub user: String,
    pub password: String,
    pub balance: f64,
    pub info: String,
    pub wallet_user: String,
}

#[derive(Debug, Clone)]
pub struct OfferLayout {
    pub coin: String,
    pub wallet_user: String,
    pub subwallet: String,
    pub side: Side,
    pub price: f64,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubWallet {
    pub coin: CoinId,
    pub user: String,
    pub password_hash: String,
    pub balance: f64,
    pub info: String,
    pub wallet_user: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Transaction {
    pub dest_account: String,
    pub amount: f64,
    /// Transfer direction: 0 for incoming, 1 for outgoing.
    pub direction: u8,
    pub date: String,
}

/// Date format: `dd/MMM/yyyy - HH:mm`.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceRecord {
    pub price: f64,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankTransaction {
    pub account: String,
    pub amount: i64,
    pub reason: String,
    pub date: String,
    pub success: bool,
}

impl BankTransaction {
    #[must_use]
    pub fn new(account: &str, amount: i64, reason: &str, date: &str) -> Self {
        Self {
            account: account.to_owned(),
            amount,
            reason: reason.to_owned(),
            date: date.to_owned(),
            success: true,
        }
    }

    #[must_use]
    pub fn create_payment(amount: i64, reason: &str, date: &str, success: bool) -> Self {
        Self {
            success,
            ..Self::new(GAME_ACCOUNT, -amount, reason, date)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub coin: CoinId,
    pub wallet: WalletId,
    pub subwallet: String,
    pub side: Side,
    pub price: f64,
    pub amount: f64,
}

impl Offer {
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        reason = "BlockchainSystem market listings truncate script numbers like C# (int)"
    )]
    pub fn describe(&self) -> String {
        format!("{} {}", self.price as i64, self.amount as i64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Coin {
    /// Stable across deletion and database reloads.
    pub id: CoinId,
    pub name: String,
    pub creator_user: String,
    pub creator_password_hash: String,
    pub address: String,
    pub cycle_hours: f64,
    /// `None` means the first round is immediately due.
    pub last_cycle_at: Option<u64>,
    pub reward: f64,
    pub mined_coins: f64,
    pub max_supply: f64,
    pub price: f64,
}

impl Coin {
    #[must_use]
    pub fn verify_creator(&self, user: &str, password: &str) -> bool {
        self.creator_user == user && verify_password(&self.creator_password_hash, password)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankSubscription {
    pub bank: String,
    pub kind: SubscriptionKind,
    pub amount: i64,
    pub next_payment_at: u64,
    /// In insertion order, and only for rental subscriptions.
    pub public_ips: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BankAccount {
    pub number: String,
    pub password_hash: String,
    pub money: f64,
    /// Oldest first, capped at the 30 newest entries.
    pub transactions: Vec<BankTransaction>,
}

impl BankAccount {
    #[expect(
        clippy::cast_precision_loss,
        reason = "BankAccount.Ingreso applies integral transaction amounts to a floating-point balance"
    )]
    pub fn record_transaction(&mut self, transaction: BankTransaction) {
        if transaction.success {
            self.money += transaction.amount as f64;
        }

        self.transactions.push(transaction);

        let excess = self
            .transactions
            .len()
            .saturating_sub(MAX_BANK_TRANSACTIONS);

        self.transactions.drain(..excess);
    }
}
