use greyhack_behaviour::{
    AlarmConfig, CompanyAlign, JobRole, Lateness, NpcSchedule, WorkPerformance, is_recent_hire,
    requires_dismissal,
};
use greyhack_world_core::{ComputerId, PersonId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Npc {
    pub person: PersonId,
    pub computer: ComputerId,
    pub user: String,
    pub name: String,
    pub online: bool,
    /// Grey Hack `NpcInfo.hasRumor`.
    pub rumor: bool,
    /// Grey Hack `NpcInfo.deadTime`.
    pub dead_at: Option<u64>,
    pub job_role: JobRole,
    /// Grey Hack `NpcInfo.licensePlate`; half of NPCs have one.
    pub license_plate: Option<String>,
    /// Grey Hack `NpcInfo.isFired`.
    pub is_fired: bool,
    /// Grey Hack `NpcInfo.hireTime`; `None` for NPCs generated with the network.
    pub hire_time: Option<u64>,
    /// Grey Hack `NpcInfo.dateForceLogin`.
    pub forced_login_until: Option<u64>,
    /// Grey Hack `NpcInfo.schedule`.
    pub schedule: NpcSchedule,
    /// Grey Hack `NpcInfo.lateUntil`.
    pub late_until: Option<u64>,
    /// Grey Hack `NpcInfo.lateStrikes`.
    pub late_strikes: u8,
    /// Grey Hack `NpcInfo.alarmConfig`.
    pub alarm: AlarmConfig,
    /// Grey Hack `NpcInfo.workPerformance`.
    pub work_performance: WorkPerformance,
    /// Grey Hack `NpcInfo.companyAlign`.
    pub company_align: CompanyAlign,
    /// Grey Hack `NpcInfo.dayZeroContact`, a mail address.
    pub day_zero_contact: Option<String>,
    /// Index into Grey Hack `NetworkLan.dayZeroNpcRumors`; `None` when not aligned for the rumor.
    pub zero_day_index: Option<u32>,
}

impl Npc {
    /// Grey Hack `NpcInfo.IsDead`.
    #[must_use]
    pub fn is_dead(&self, at: u64) -> bool {
        self.dead_at.is_some_and(|dead_at| at >= dead_at)
    }

    /// Grey Hack `NpcInfo.IsUnavailableForWork`.
    #[must_use]
    pub const fn is_unavailable_for_work(&self) -> bool {
        self.is_fired || self.dead_at.is_some()
    }

    /// Grey Hack `NpcInfo.IsDeadOrFired`.
    #[must_use]
    pub fn is_dead_or_fired(&self, at: u64) -> bool {
        self.is_dead(at) || self.is_fired
    }

    /// Grey Hack `Persona.IsLogged`.
    #[must_use]
    pub fn is_logged(&self, at: u64) -> bool {
        self.forced_login_until.is_some_and(|until| until > at)
            || self.schedule.is_in_work_block(at)
    }

    /// Grey Hack `NpcInfo.SetLateToWork`.
    pub fn set_late_to_work(&mut self, now: u64) {
        let lateness = self.is_late_to_work(now);

        if !lateness.is_late && !lateness.is_complete {
            self.late_until = self
                .alarm
                .calculate_late_until(self.schedule.work1_start(), now);
        }
    }

    /// Grey Hack `NpcInfo.IsLateToWork`.
    #[must_use]
    pub fn is_late_to_work(&self, at: u64) -> Lateness {
        Lateness::calculate(self.late_until, self.schedule.commute_start(), at)
    }

    /// Grey Hack `NpcInfo.ResetLateToWork`.
    pub fn reset_late_to_work(&mut self) -> bool {
        self.alarm.reset();
        self.late_strikes += 1;
        self.late_until = None;

        requires_dismissal(self.late_strikes) && !self.is_unavailable_for_work()
    }

    /// Grey Hack `NpcInfo.IsHiredRecently`.
    #[must_use]
    pub fn is_hired_recently(&self, at: u64) -> bool {
        is_recent_hire(self.hire_time, at)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NpcEvent {
    pub npc: PersonId,
    pub online: bool,
}
