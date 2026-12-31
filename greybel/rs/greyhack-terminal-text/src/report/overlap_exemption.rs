use std::ops::RangeInclusive;

/// Line numbers start at 1, as in the report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum OverlapExemption {
    #[default]
    None,
    All,
    Lines(Vec<RangeInclusive<usize>>),
}

impl OverlapExemption {
    #[must_use]
    pub fn contains(&self, line: usize) -> bool {
        match self {
            Self::None => false,
            Self::All => true,
            Self::Lines(ranges) => ranges.iter().any(|range| range.contains(&line)),
        }
    }
}
