use crate::{GUEST_USER, ROOT_USER, SECONDS_PER_DAY, add_months, date_parts};

#[must_use]
pub fn has_active_patch(
    challenge_seed: i64,
    patch_seed: Option<i64>,
    auto_patch_at: Option<u64>,
    now: u64,
) -> bool {
    patch_seed == Some(challenge_seed) || auto_patch_at.is_some_and(|until| now < until)
}

#[must_use]
pub fn calculate_auto_patch_time(now: u64, num_patches: u32) -> u64 {
    let (_, _, day) = date_parts(now);
    let first = now - (u64::from(day - 1) * SECONDS_PER_DAY + now % SECONDS_PER_DAY);
    let months = ((num_patches + 1) * 2 + 1).min(7);

    add_months(first, months)
}

#[must_use]
pub fn is_rumor_time(now: u64) -> bool {
    let (_, month, day) = date_parts(now);

    month % 2 == 0 && day < 15
}

#[must_use]
pub fn error_lines_match(script_lines: &[i64], challenge_lines: &[i64]) -> bool {
    let normalize = |lines: &[i64]| {
        let mut lines = lines.to_vec();

        lines.sort_unstable();
        lines.dedup();

        lines
    };

    normalize(script_lines) == normalize(challenge_lines)
}

#[must_use]
pub fn fixed_payload_user(access: &str) -> Option<&str> {
    (access == ROOT_USER || access == GUEST_USER).then_some(access)
}
