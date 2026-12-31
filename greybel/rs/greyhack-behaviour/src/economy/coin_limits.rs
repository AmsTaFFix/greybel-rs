pub const MAX_COINS: i32 = 100_000_000;
pub const MAX_CYCLE_HOURS: i32 = 2160;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoinLimit {
    RewardTooHigh,
    RewardTooLow,
    CycleTooLong,
    CycleTooShort,
}

impl CoinLimit {
    pub fn check_reward(reward: f64) -> Result<i32, Self> {
        if reward > f64::from(MAX_COINS) {
            return Err(Self::RewardTooHigh);
        }

        let reward = Self::truncate_to_i32(reward);

        if reward < 1 {
            return Err(Self::RewardTooLow);
        }

        Ok(reward)
    }

    pub fn check_cycle_hours(cycle_hours: f64) -> Result<i32, Self> {
        let cycle_hours = Self::truncate_to_i32(cycle_hours);

        if cycle_hours > MAX_CYCLE_HOURS {
            return Err(Self::CycleTooLong);
        }

        if cycle_hours < 1 {
            return Err(Self::CycleTooShort);
        }

        Ok(cycle_hours)
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "Value.IntValue truncates like C# (int) after its range checks"
    )]
    fn truncate_to_i32(number: f64) -> i32 {
        if number.is_nan() || number >= 2_147_483_648.0 || number <= -2_147_483_649.0 {
            i32::MIN
        } else {
            number as i32
        }
    }
}
