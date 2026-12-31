use crate::npcs::alarm_config::AlarmConfig;
use crate::npcs::npc_schedule::COMMUTE_SECONDS;
use crate::{SECONDS_PER_DAY, SECONDS_PER_HOUR, SECONDS_PER_MINUTE};

const LATEST_WAKE_UP_SECONDS: u64 = 3 * SECONDS_PER_HOUR;

impl AlarmConfig {
    /// Grey Hack `NpcInfo.SetLateToWork` without active lateness.
    #[must_use]
    pub fn calculate_late_until(&self, work_start: u64, now: u64) -> Option<u64> {
        let commute = work_start - COMMUTE_SECONDS;
        let alarm_time =
            u64::from(self.hour) * SECONDS_PER_HOUR + u64::from(self.minute) * SECONDS_PER_MINUTE;

        if !self.is_deleted && alarm_time <= work_start {
            return None;
        }

        let latest = commute + LATEST_WAKE_UP_SECONDS;
        let wake_up = if self.is_deleted || alarm_time > latest {
            latest
        } else {
            alarm_time
        };
        let midnight = now / SECONDS_PER_DAY * SECONDS_PER_DAY;
        let late_day = if now - midnight > commute {
            midnight + SECONDS_PER_DAY
        } else {
            midnight
        };

        Some(late_day + wake_up)
    }
}
