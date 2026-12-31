#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankedGuild {
    pub name: String,
    pub total_points: i64,
}

pub fn sort_leaderboard(guilds: &mut [RankedGuild]) {
    guilds.sort_by(|a, b| {
        b.total_points
            .cmp(&a.total_points)
            .then_with(|| a.name.cmp(&b.name))
    });
}

#[must_use]
pub fn find_crown_leader(leaderboard: &[RankedGuild]) -> Option<&RankedGuild> {
    match leaderboard {
        [only] => Some(only),
        [first, second, ..] if first.total_points != second.total_points => Some(first),
        _ => None,
    }
}
