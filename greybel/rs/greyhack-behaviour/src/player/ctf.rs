use std::ops::RangeInclusive;

pub const MARK_RANGE: RangeInclusive<i64> = 1..=5;

/// .NET `Math.Round` rounds halves to even.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "CTF_Event rating methods truncate Math.Round results like C# (int)"
)]
pub fn round_even(value: f64) -> i64 {
    value.round_ties_even() as i64
}

#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "CTF_Event quality calculations use C# floats"
)]
pub fn calculate_quality_score(quality_rank: i64, votes: i64) -> f32 {
    (quality_rank - votes) as f32 / votes as f32
}

#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "CTF_Event.AddScore computes player rewards with C# floats"
)]
pub fn calculate_player_reward(quality_rank: i64, difficulty_rank: i64, votes: i64) -> i64 {
    let quality = calculate_quality_ratio(quality_rank, votes);
    let difficulty = f64::from(difficulty_rank as f32) / f64::from(votes as f32);

    round_even(
        (quality / f64::from(4.0_f32) + f64::from(1.0_f32)) * difficulty * f64::from(150.0_f32),
    )
}

/// Not rounded to float: C# uses the quotient before any float local stores it.
#[expect(
    clippy::cast_precision_loss,
    reason = "C# casts both ranking operands to float inside the reward expressions"
)]
fn calculate_quality_ratio(quality_rank: i64, votes: i64) -> f64 {
    f64::from((quality_rank - votes) as f32) / f64::from(votes as f32)
}

#[must_use]
pub fn calculate_creator_reward(creator_score: f32, quality_rank: i64, votes: i64) -> i64 {
    round_even(
        f64::from(creator_score)
            * calculate_quality_ratio(quality_rank, votes)
            * f64::from(10.0_f32),
    )
}

#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "CTF_Event.GetCreatorScore computes the mean with C# floats"
)]
pub fn calculate_creator_score(events: &[(i64, i64)]) -> f32 {
    if events.is_empty() {
        return 0.0;
    }

    let total: f32 = events
        .iter()
        .map(|&(quality_rank, votes)| calculate_quality_score(quality_rank, votes))
        .sum();

    total / events.len() as f32
}
