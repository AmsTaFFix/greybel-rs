use crate::{Rng, SECONDS_PER_DAY, SECONDS_PER_HOUR, SECONDS_PER_MINUTE, is_weekend};

pub const COMMUTE_SECONDS: u64 = 30 * SECONDS_PER_MINUTE;
pub const DEATH_DELAY_SECONDS: u64 = 5 * SECONDS_PER_MINUTE;
const MIN_APPLIANCE_WALK_SECONDS: u64 = 5 * SECONDS_PER_MINUTE;
pub const FORCED_LOGIN_SECONDS: u64 = SECONDS_PER_HOUR;
const WORK_BLOCK_SECONDS: u64 = 4 * SECONDS_PER_HOUR;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WorkBlock {
    start: u64,
    end: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpcSchedule {
    work: [WorkBlock; 2],
    walk_to_appliance: u64,
}

impl NpcSchedule {
    pub fn new(rng: &mut Rng, day_time: bool) -> Self {
        let start_minutes = u64::from(rng.draw_in_range(0, 3) * 15) * SECONDS_PER_MINUTE;
        let break_minutes = u64::from(rng.draw_in_range(0, 3) * 15) * SECONDS_PER_MINUTE;
        let start = if day_time {
            7 * SECONDS_PER_HOUR
        } else {
            20 * SECONDS_PER_HOUR
        } + start_minutes;
        let second_start = start + 5 * SECONDS_PER_HOUR + break_minutes;
        let first_end = start + WORK_BLOCK_SECONDS + COMMUTE_SECONDS;
        let walk_from = first_end + MIN_APPLIANCE_WALK_SECONDS;
        let walk_span = u32::try_from((second_start - walk_from) * 1_000)
            .expect("a break fits u32 milliseconds");
        let walk_to_appliance = walk_from + u64::from(rng.draw_in_range(0, walk_span - 1)) / 1_000;

        Self {
            work: [
                WorkBlock {
                    start: start + COMMUTE_SECONDS,
                    end: first_end,
                },
                WorkBlock {
                    start: second_start,
                    end: second_start + WORK_BLOCK_SECONDS,
                },
            ],
            walk_to_appliance: walk_to_appliance % SECONDS_PER_DAY,
        }
    }

    #[must_use]
    pub const fn from_schedule(work1_start: u64, work2_start: u64, walk_to_appliance: u64) -> Self {
        Self {
            work: [
                WorkBlock {
                    start: work1_start,
                    end: work1_start + WORK_BLOCK_SECONDS,
                },
                WorkBlock {
                    start: work2_start,
                    end: work2_start + WORK_BLOCK_SECONDS,
                },
            ],
            walk_to_appliance,
        }
    }

    pub const fn work1_start(&self) -> u64 {
        self.work[0].start
    }

    /// Grey Hack `NpcSchedule.GetActivityTimeStart(Activity.ViajeTrabajo)`.
    pub const fn commute_start(&self) -> u64 {
        self.work[0].start - COMMUTE_SECONDS
    }

    pub const fn work2_start(&self) -> u64 {
        self.work[1].start
    }

    pub const fn break_start(&self) -> u64 {
        self.work[0].end
    }

    pub const fn walk_to_appliance(&self) -> u64 {
        self.walk_to_appliance
    }

    pub const fn is_day_shift(&self) -> bool {
        self.work[0].start < 20 * SECONDS_PER_HOUR
    }

    pub fn is_in_transit(&self, at: u64) -> bool {
        matches!(
            self.activity(at),
            Activity::TravelToWork | Activity::TravelHome
        )
    }

    fn activity(&self, at: u64) -> Activity {
        let time = at % SECONDS_PER_DAY;

        if is_weekend(at) {
            return if (8 * SECONDS_PER_HOUR..23 * SECONDS_PER_HOUR).contains(&time) {
                Activity::Leisure
            } else {
                Activity::Sleep
            };
        }

        let start = self.commute_start();
        let home = self.work[1].end;
        let day = [
            (start, start + COMMUTE_SECONDS, Activity::TravelToWork),
            (self.work[0].start, self.work[0].end, Activity::Work),
            (self.work[0].end, self.work[1].start, Activity::Break),
            (self.work[1].start, self.work[1].end, Activity::Work),
            (home, home + COMMUTE_SECONDS, Activity::TravelHome),
            (
                home + COMMUTE_SECONDS,
                home + COMMUTE_SECONDS + 5 * SECONDS_PER_HOUR,
                Activity::Leisure,
            ),
        ];

        day.into_iter()
            .find(|(from, to, _)| covers(*from, *to, time))
            .map_or(Activity::Sleep, |(_, _, activity)| activity)
    }

    /// Compares times of day regardless of weekday.
    pub fn is_appliance_walk_imminent(&self, at: u64) -> bool {
        let time_of_day = at % SECONDS_PER_DAY;

        time_of_day < self.walk_to_appliance
            && self.walk_to_appliance - time_of_day <= DEATH_DELAY_SECONDS
    }

    pub fn is_in_work_block(&self, at: u64) -> bool {
        if is_weekend(at) {
            return false;
        }

        let within_day = at % SECONDS_PER_DAY;

        self.work
            .iter()
            .any(|block| covers(block.start, block.end, within_day))
    }

    pub fn is_at_work(&self, at: u64) -> bool {
        !is_weekend(at) && covers(self.work[0].start, self.work[1].end, at % SECONDS_PER_DAY)
    }

    pub fn find_next_boundary(&self, at: u64) -> u64 {
        let day = at / SECONDS_PER_DAY;
        let mut next = u64::MAX;

        for offset in 0..8 {
            let midnight = day.saturating_add(offset).saturating_mul(SECONDS_PER_DAY);

            if !is_weekend(midnight) {
                for block in &self.work {
                    for boundary in [block.start, block.end] {
                        let candidate = midnight.saturating_add(boundary);

                        if candidate > at {
                            next = next.min(candidate);
                        }
                    }
                }
            }
        }

        assert_ne!(next, u64::MAX, "a weekly schedule has a next boundary");

        next
    }
}

impl NpcSchedule {
    pub fn find_next_switch(
        &self,
        forced_login_until: Option<u64>,
        late_until: Option<u64>,
        now: u64,
    ) -> u64 {
        [forced_login_until, late_until]
            .into_iter()
            .flatten()
            .filter(|until| *until > now)
            .fold(self.find_next_boundary(now), u64::min)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Activity {
    TravelToWork,
    Work,
    Break,
    TravelHome,
    Leisure,
    Sleep,
}

const fn covers(start: u64, end: u64, within_day: u64) -> bool {
    if start < SECONDS_PER_DAY && end > SECONDS_PER_DAY {
        within_day >= start || within_day < end - SECONDS_PER_DAY
    } else if start >= SECONDS_PER_DAY {
        within_day >= start - SECONDS_PER_DAY && within_day < end - SECONDS_PER_DAY
    } else {
        within_day >= start && within_day < end
    }
}
