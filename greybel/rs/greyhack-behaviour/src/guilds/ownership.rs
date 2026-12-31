use mono_random::Random;

use crate::{NetworkKind, SECONDS_PER_DAY, SECONDS_PER_HOUR, WorldSeed};

pub const CROWN_QUALIFICATION_DAYS: u64 = 15;
pub const CROWN_SHIELD_PRICE: u32 = 25_000;
pub const MAJORITY_PERCENT: f32 = 50.0;
pub const DDOS_LEADERBOARD_FACTOR: f32 = 0.8;
pub const DDOS_LEADERBOARD_PENALTY_HOURS: u64 = 24;
pub const DDOS_LEADERBOARD_PENALTY_SECONDS: u64 = DDOS_LEADERBOARD_PENALTY_HOURS * SECONDS_PER_HOUR;
const COMPANY_SEED_LABEL: &str = "company-seed-v1";
pub const ADMIN_ABSENCE_PENALTY_PERCENT: u32 = 50;
pub const ADMIN_ABSENCE_DAILY_RECOVERY_PERCENT: u32 = 10;

const MAX_LEVEL: u32 = 15;
const LEVEL_EXP_FACTOR: u64 = 275;
const MAX_INVESTMENT_PERKS: u32 = 5;
const MAX_ADMIN_RESTORE_PERKS: u32 = 5;
const MIN_INVESTMENT_LEVEL: u32 = 5;

#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "Reputation.GetCurrentLevel truncates the square root like C# (int)"
)]
pub fn calculate_reputation_level(total_exp: u32) -> u32 {
    if total_exp == 0 {
        return 0;
    }

    ((f64::from(total_exp) / LEVEL_EXP_FACTOR as f64)
        .sqrt()
        .floor()) as u32
}

#[must_use]
pub fn calculate_exp_after_member_exit(total_exp: u32) -> u32 {
    let penalty = u32::try_from(LEVEL_EXP_FACTOR).expect("value fits the target integer type")
        * calculate_reputation_level(total_exp);
    let highest = u32::try_from(LEVEL_EXP_FACTOR).expect("value fits the target integer type")
        * MAX_LEVEL
        * MAX_LEVEL;

    total_exp.saturating_sub(penalty).min(highest)
}

#[must_use]
pub fn calculate_max_invested_companies_for_perks(perks: u32) -> u32 {
    perks.min(MAX_INVESTMENT_PERKS)
}

#[must_use]
pub fn calculate_max_invested_companies_for_level(level: u32) -> u32 {
    if level < MIN_INVESTMENT_LEVEL {
        return 0;
    }

    let level = level.min(MAX_LEVEL);

    1 + (level - MIN_INVESTMENT_LEVEL) * 4 / 10
}

#[must_use]
pub fn calculate_effective_max_invested_companies(perks: u32, total_exp: u32) -> u32 {
    calculate_max_invested_companies_for_perks(perks).min(
        calculate_max_invested_companies_for_level(calculate_reputation_level(total_exp)),
    )
}

#[must_use]
pub fn calculate_max_admin_restore_companies_for_perks(perks: u32) -> u32 {
    perks.min(MAX_ADMIN_RESTORE_PERKS)
}

#[must_use]
pub fn calculate_max_admin_restore_companies_for_level(level: u32) -> u32 {
    calculate_max_invested_companies_for_level(level)
}

#[must_use]
pub fn calculate_effective_max_admin_restore_disabled_companies(perks: u32, total_exp: u32) -> u32 {
    calculate_max_admin_restore_companies_for_perks(perks).min(
        calculate_max_admin_restore_companies_for_level(calculate_reputation_level(total_exp)),
    )
}

#[must_use]
pub const fn max_stocks(kind: NetworkKind) -> u32 {
    match kind {
        NetworkKind::Police
        | NetworkKind::University
        | NetworkKind::Bank
        | NetworkKind::Neurobox => 1_000_000,
        NetworkKind::MailService
        | NetworkKind::HackShop
        | NetworkKind::ComputerShop
        | NetworkKind::CurrencyCreation => 500_000,
        _ => 100_000,
    }
}

#[must_use]
pub const fn is_listed_on_stock_market(kind: NetworkKind) -> bool {
    matches!(
        kind,
        NetworkKind::Supermarket
            | NetworkKind::FastFood
            | NetworkKind::Garage
            | NetworkKind::MobileShop
            | NetworkKind::ComputerShop
            | NetworkKind::HardwareManufacturer
    )
}

#[must_use]
pub const fn max_share_price(work: u8) -> i32 {
    match work {
        0 => 1,
        1 => 3,
        2 => 5,
        3 => 20,
        4 => 50,
        5 => 100,
        _ => 0,
    }
}

#[must_use]
pub fn calculate_leaderboard_points(max_stocks: u32, share_price: i32, work: u8) -> i32 {
    let value = i128::from(max_stocks) * i128::from(share_price.max(1));
    let factor = 10 + i128::from(work) - 2;
    let product = value * factor;
    let quotient = product.div_euclid(10_000);
    let remainder = product.rem_euclid(10_000);
    let nearest = if remainder > 5_000 || (remainder == 5_000 && quotient % 2 != 0) {
        quotient + 1
    } else {
        quotient
    };

    i32::try_from(nearest.clamp(0, i128::from(i32::MAX))).unwrap_or(i32::MAX)
}

/// `holders` must be in first-purchase order.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "StocksCompany.TryGetMajorityOwner computes ownership percentages with C# floats"
)]
pub fn find_majority_owner<'a>(
    max_stocks: u32,
    holders: impl IntoIterator<Item = (&'a str, u32)>,
) -> Option<(&'a str, f32)> {
    if max_stocks == 0 {
        return None;
    }

    let mut owner = None;
    let mut percent = 0.0_f32;

    for (name, shares) in holders {
        let share = shares as f32 / max_stocks as f32 * 100.0;

        if share > percent {
            owner = Some(name);
            percent = share;
        }
    }

    owner
        .filter(|_| percent > MAJORITY_PERCENT)
        .map(|name| (name, percent))
}

#[must_use]
pub const fn add_days(at: u64, days: u64) -> u64 {
    at + days * SECONDS_PER_DAY
}

#[must_use]
pub const fn calculate_next_day(at: u64) -> u64 {
    (at / SECONDS_PER_DAY + 1) * SECONDS_PER_DAY
}

#[must_use]
pub fn derive_default_company_seed(world_seed: &WorldSeed, public_ip: &str) -> i32 {
    world_seed.derive_int(COMPANY_SEED_LABEL, &[public_ip])
}

#[must_use]
pub fn generate_company_share_price(seed: i32, work: u8) -> i32 {
    let mut random = Random::new(seed);
    let first = random.next_below(usize::try_from(max_share_price(work)).unwrap_or(0));
    let second =
        i32::try_from(random.next_below(11)).expect("value fits the target integer type") - 5;

    (i32::try_from(first).expect("value fits the target integer type") + second)
        .abs()
        .max(1)
}
