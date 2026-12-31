use crate::{ADMIN_ABSENCE_DAILY_RECOVERY_PERCENT, ADMIN_ABSENCE_PENALTY_PERCENT};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdminAbsence {
    pub percent: u32,
    pub recovery_day: Option<u64>,
    pub is_in_recovery: bool,
}

impl AdminAbsence {
    #[must_use]
    pub fn percent_on(&self, today: u64) -> u32 {
        let Some(start) = self.recovery_day.filter(|_| self.is_in_recovery) else {
            return self.percent;
        };

        if today <= start {
            return self.percent;
        }

        let recovery_percent =
            (today - start).saturating_mul(u64::from(ADMIN_ABSENCE_DAILY_RECOVERY_PERCENT));

        u32::try_from(u64::from(self.percent).saturating_sub(recovery_percent)).unwrap_or(0)
    }
}

#[must_use]
pub fn record_admin_absence(current: Option<AdminAbsence>, today: u64) -> Option<AdminAbsence> {
    let Some(current) = current else {
        return Some(AdminAbsence {
            percent: ADMIN_ABSENCE_PENALTY_PERCENT,
            recovery_day: None,
            is_in_recovery: false,
        });
    };

    if !current.is_in_recovery {
        return None;
    }

    Some(AdminAbsence {
        percent: current.percent_on(today).max(ADMIN_ABSENCE_PENALTY_PERCENT),
        recovery_day: None,
        is_in_recovery: false,
    })
}
