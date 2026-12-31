use crate::{Rng, SECONDS_PER_HOUR};

pub const TRANSFER_FEE_PERCENT: i64 = 15;
pub const MAX_BANK_TRANSACTIONS: usize = 30;
pub const PRICE_HISTORY_LIMIT: usize = 7;
pub const GAME_ACCOUNT: &str = "Unknown";
pub const INITIAL_COUPONS: u32 = 10;
pub const COUPON_VALUE: i64 = 145;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Buy => Self::Sell,
            Self::Sell => Self::Buy,
        }
    }

    #[must_use]
    pub fn accepts(self, offered_price: f64, price: f64) -> bool {
        match self {
            Self::Buy => offered_price <= price,
            Self::Sell => offered_price >= price,
        }
    }
}

#[must_use]
pub const fn calculate_transfer_fee(amount: i64) -> i64 {
    amount * TRANSFER_FEE_PERCENT / 100
}

#[must_use]
pub fn cap_round_reward(reward: f64, max_supply: f64, in_supply: f64) -> f64 {
    reward.min(max_supply - in_supply)
}

#[must_use]
pub const fn calculate_pending_trade_price(value: i64, amount: i64) -> i64 {
    if amount <= 0 || value <= 0 {
        return 0;
    }

    (value + amount / 2) / amount
}

#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "Coin.GetOrderBookValue returns integer prices through the script's f64 representation"
)]
pub fn calculate_order_book_price(best_buy: i64, best_sell: i64) -> f64 {
    match (best_buy, best_sell) {
        (buy, sell) if buy > 0 && sell > 0 => ((buy + sell + 1) / 2) as f64,
        (_, sell) if sell > 0 => sell as f64,
        (buy, _) => buy as f64,
    }
}

#[must_use]
pub const fn calculate_coupon_cost(price: i64) -> i64 {
    let cost = (price + COUPON_VALUE - 1) / COUPON_VALUE;

    if cost < 1 { 1 } else { cost }
}

#[must_use]
pub const fn is_payment_complete(amount: i64) -> bool {
    amount == 0
}

#[must_use]
pub const fn is_admin_payment_complete(amount: i64) -> bool {
    amount <= 0
}

#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "Coin.SetCoinRate uses DateTime.AddHours and the cycle is stored as whole world seconds"
)]
pub fn to_cycle_seconds(hours: f64) -> u64 {
    (hours * SECONDS_PER_HOUR as f64).round().max(1.0) as u64
}

const CPU_POWER_PER_GHZ_CORE: f32 = 0.15;
const RAM_POWER_PER_MB_MODEL: f32 = 0.0005;

#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "BlockchainSystem.CheckBlocks performs hardware power arithmetic with C# floats"
)]
pub fn calculate_hash_power(
    cpus: impl IntoIterator<Item = (f32, u32)>,
    rams: impl IntoIterator<Item = (u32, u32)>,
    gpus: impl IntoIterator<Item = f32>,
) -> f32 {
    let cpus: f32 = cpus
        .into_iter()
        .map(|(speed, cores)| speed * cores as f32 * CPU_POWER_PER_GHZ_CORE)
        .sum();
    let rams: f32 = rams
        .into_iter()
        .map(|(memory_mb, model)| memory_mb as f32 * RAM_POWER_PER_MB_MODEL * model as f32)
        .sum();
    let gpus: f32 = gpus.into_iter().sum();

    cpus + rams + gpus
}

/// Draws once even when there is no wallet.
#[expect(
    clippy::cast_precision_loss,
    reason = "BlockchainSystem.CheckBlocks scales its random draw with C# double arithmetic"
)]
pub fn pick_by_power(rng: &mut Rng, powers: &[f64]) -> Option<usize> {
    let total: f64 = powers.iter().sum();
    let mut draw = (rng.next_u64() as f64 / u64::MAX as f64) * total;
    let mut choice = powers.len().checked_sub(1)?;

    for (index, power) in powers.iter().enumerate() {
        if draw <= *power {
            choice = index;
            break;
        }

        draw -= power;
    }

    Some(choice)
}

pub fn pick_machine(rng: &mut Rng, machines: usize) -> usize {
    usize::try_from(rng.next_u64() % machines as u64).unwrap_or(0)
}
