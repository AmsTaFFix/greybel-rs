use std::collections::BTreeMap;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebugCredentials {
    pub user: String,
    pub password: String,
}

/// `player_id` is set by the first successful login.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NpcDebugCredentials {
    pub password: String,
    pub player_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebugOffer {
    pub seller: String,
    pub bank: String,
    pub price: i64,
    pub user: String,
    pub password: String,
    pub purchased: bool,
}

/// The first network the credential was used on remotely.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebugNetworkBinding {
    pub user: String,
    pub password: String,
    pub public_ip: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZeroDayPlayerState {
    pub requested_at: Option<u64>,
    pub login_attempts: u32,
    pub solo_attempts: u32,
    pub solo_mail_received: bool,
    pub failed_unit_testing: bool,
    pub network_bindings: Vec<DebugNetworkBinding>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZeroDayRumor {
    pub npc_passwords: BTreeMap<String, NpcDebugCredentials>,
    pub requested_credentials: BTreeMap<String, DebugCredentials>,
    /// Posting order matters: `GetBestOfferCreds` takes the first cheapest offer.
    pub offers: IndexMap<String, DebugOffer>,
    pub ip_address: String,
    pub players: BTreeMap<String, ZeroDayPlayerState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DebugPurchase {
    Purchase(DebugOffer),
    Refusal(String),
}

pub const SALE_UNAVAILABLE: &str =
    "Error: The sale cannot be made, there is no rumor available at this time.";
pub const ONE_OFFER_PER_PLAYER: &str = "Error: Only one offer can be posted per person.";
pub const INCORRECT_OFFER_CREDENTIALS: &str =
    "Error: The offer cannot be published, the credentials are incorrect.";
pub const USED_OFFER_CREDENTIALS: &str =
    "Error: The offer cannot be published, the credentials have already been used.";
pub const OFFER_UNAVAILABLE: &str =
    "Error: the offer no longer exists or the seller has just modified the price";
pub const CREDENTIALS_IN_USE: &str = "Error: These credentials are being used by another person.";
