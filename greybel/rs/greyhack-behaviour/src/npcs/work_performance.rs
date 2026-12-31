#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkPerformance {
    VeryPoor = 0,
    Poor = 1,
    Normal = 2,
    Good = 3,
    VeryGood = 4,
    Excellent = 5,
}

impl WorkPerformance {
    pub const ALL: [Self; 6] = [
        Self::VeryPoor,
        Self::Poor,
        Self::Normal,
        Self::Good,
        Self::VeryGood,
        Self::Excellent,
    ];

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.get(usize::from(code)).copied()
    }
}

#[must_use]
pub fn calculate_average_work_performance(
    total: usize,
    available: impl IntoIterator<Item = WorkPerformance>,
) -> u8 {
    if total == 0 {
        return 0;
    }

    let sum: usize = available
        .into_iter()
        .map(|performance| performance as usize)
        .sum();

    u8::try_from(sum / total).unwrap_or(u8::MAX)
}
