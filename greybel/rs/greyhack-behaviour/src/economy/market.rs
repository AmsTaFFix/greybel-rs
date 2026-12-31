use crate::base::refusal::{Refusal, RuleResult};
use crate::economy::coin_limits::MAX_COINS;

define_enum! {
    pub enum SubscriptionKind {
        Bank = 0,
        Rented = 1,
        Admin = 2,
    }
}

pub const RENTAL_ADMIN_PRICE: i64 = 2500;
pub const RENTAL_COMPUTER_PRICE: i64 = 75;
pub const RENTAL_ROUTER_PRICE: i64 = 50;
pub const RENTAL_HUB_PRICE: i64 = 35;
pub const RENTAL_SWITCH_PRICE: i64 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkEffect {
    Skip,
    Enable,
    Disable,
}

impl SubscriptionKind {
    /// The game never lists a network on an admin subscription, so an unpaid admin charge changes nothing.
    #[must_use]
    pub const fn network_effect(self, has_payment: bool) -> NetworkEffect {
        match (self, has_payment) {
            (Self::Bank, _) | (Self::Admin, false) => NetworkEffect::Skip,
            (Self::Rented | Self::Admin, true) => NetworkEffect::Enable,
            (Self::Rented, false) => NetworkEffect::Disable,
        }
    }
}

/// Excludes the player's own computer; includes the main router.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RentalDeviceTable {
    pub computers: i64,
    pub routers: i64,
    pub hubs: i64,
    pub switches: i64,
}

#[must_use]
pub fn calculate_net_speed_price(net_speed: u8) -> i64 {
    match net_speed {
        3 => 10,
        6 => 25,
        12 => 40,
        20 => 60,
        25 => 170,
        other => i64::from(other),
    }
}

#[must_use]
pub fn calculate_rental_price(devices: RentalDeviceTable, admin_hired: bool, net_speed: u8) -> i64 {
    devices.computers * RENTAL_COMPUTER_PRICE
        + devices.routers * RENTAL_ROUTER_PRICE
        + devices.hubs * RENTAL_HUB_PRICE
        + devices.switches * RENTAL_SWITCH_PRICE
        + if admin_hired { RENTAL_ADMIN_PRICE } else { 0 }
        + calculate_net_speed_price(net_speed)
}

#[must_use]
pub const fn calculate_rental_price_without_admin(price: i64, admin_hired: bool) -> i64 {
    if admin_hired {
        price - RENTAL_ADMIN_PRICE
    } else {
        price
    }
}

pub const MAX_ORDER_COINS: f64 = 50_000.0;
pub const MAX_ORDER_PRICE: f64 = 10_000.0;
pub const MIN_TRANSFER_AMOUNT: i64 = 1;
pub const MAX_BALANCE: f64 = MAX_COINS as f64;

pub fn check_order(amount: f64, price: f64) -> RuleResult {
    if amount <= 0.0 || price <= 0.0 {
        Err(Refusal::EmptyOrder)
    } else if amount > MAX_ORDER_COINS {
        Err(Refusal::TooManyOrderCoins)
    } else if price > MAX_ORDER_PRICE {
        Err(Refusal::OrderPriceTooHigh)
    } else {
        Ok(())
    }
}

#[must_use]
pub const fn is_valid_transfer_amount(amount: i64) -> bool {
    amount >= MIN_TRANSFER_AMOUNT
}

#[must_use]
pub fn clamp_balance(balance: f64) -> f64 {
    balance.clamp(0.0, MAX_BALANCE)
}

#[must_use]
pub fn cap_balance(balance: f64) -> f64 {
    balance.min(MAX_BALANCE)
}
