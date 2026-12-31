use crate::SECONDS_PER_DAY;

pub const LATE_STRIKES_TO_FIRE: u8 = 3;
pub const HIRED_RECENTLY_DAYS: u64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lateness {
    pub is_late: bool,
    pub is_complete: bool,
}

impl Lateness {
    /// Grey Hack `NpcInfo.IsLateToWork`; `commute` is seconds from midnight.
    #[must_use]
    pub const fn calculate(late_until: Option<u64>, commute: u64, at: u64) -> Self {
        let Some(late_until) = late_until else {
            return Self {
                is_late: false,
                is_complete: false,
            };
        };

        if at >= late_until {
            return Self {
                is_late: false,
                is_complete: true,
            };
        }

        Self {
            is_late: at >= late_until / SECONDS_PER_DAY * SECONDS_PER_DAY + commute,
            is_complete: false,
        }
    }
}

#[must_use]
pub const fn requires_dismissal(strikes: u8) -> bool {
    strikes >= LATE_STRIKES_TO_FIRE
}

#[must_use]
pub fn is_recent_hire(hire_time: Option<u64>, at: u64) -> bool {
    hire_time.is_some_and(|hire_time| {
        at.saturating_sub(hire_time) < HIRED_RECENTLY_DAYS * SECONDS_PER_DAY
    })
}
