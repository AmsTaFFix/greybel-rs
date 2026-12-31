use greyhack_behaviour::AlarmConfig;
use greyhack_world_core::{ComputerId, PersonId, Result};

use crate::{NpcSwitch, ScheduleService};

/// Grey Hack `FileHelperServer.ModifyClockPhoneServerRpc` failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlarmFailure {
    /// The time must use 24-hour format.
    IncorrectTime,
    /// The selected device is not an NPC smartphone.
    IncompatibleDevice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhoneAlarm {
    pub config: AlarmConfig,
    pub late_strikes: u8,
    pub is_fired: bool,
}

impl ScheduleService {
    pub async fn kill_npcs_at_appliance(&self, appliance: ComputerId) -> Result<Vec<PersonId>> {
        let Some(row) = self.computers.find_computer(appliance).await? else {
            return Ok(Vec::new());
        };
        let mut dead_npcs = Vec::new();

        for npc in self.npcs.npcs_in(row.network).await? {
            if npc
                .schedule
                .is_appliance_walk_imminent(self.world.time_seconds())
                && self.jobs.schedule_death(&npc).await?
            {
                dead_npcs.push(npc.person);
            }
        }

        Ok(dead_npcs)
    }

    pub async fn set_npc_alarm_state(
        &self,
        npc: PersonId,
        alarm: AlarmConfig,
        late_until: Option<u64>,
        late_strikes: u8,
        is_fired: bool,
    ) -> Result<()> {
        let Some(mut row) = self.npcs.npc(npc).await? else {
            return Ok(());
        };

        row.alarm = alarm;
        row.late_until = late_until;
        row.late_strikes = late_strikes;
        row.is_fired = is_fired;

        self.npcs.save_npc_job(&row).await
    }

    pub async fn set_phone_alarm(
        &self,
        public_ip: &str,
        user: &str,
        hour: i64,
        minute: i64,
        is_deleted: bool,
    ) -> Result<Option<Result<PhoneAlarm, AlarmFailure>>> {
        if !AlarmConfig::is_valid_time(hour, minute) {
            return Ok(Some(Err(AlarmFailure::IncorrectTime)));
        }

        let Some(router) = self.networks.find_router_at(public_ip).await? else {
            return Ok(None);
        };
        let Some(npc) = self.npcs.npc_in_network(router.network, user).await? else {
            return Ok(Some(Err(AlarmFailure::IncompatibleDevice)));
        };

        if !self.npcs.has_smartphone(router.network, npc.person).await? {
            return Ok(Some(Err(AlarmFailure::IncompatibleDevice)));
        }

        let mut npc = npc;

        npc.alarm.set(
            u8::try_from(hour).expect("value fits the target integer type"),
            u8::try_from(minute).expect("value fits the target integer type"),
            is_deleted,
        );
        npc.set_late_to_work(self.world.time_seconds());
        self.npcs.save_npc_job(&npc).await?;

        let next_action_at = NpcSwitch::next_action(&npc, self.world.time_seconds());

        NpcSwitch::reschedule_with(&self.world, &self.scheduler, npc.person, next_action_at)
            .await?;

        Ok(Some(Ok(PhoneAlarm {
            config: npc.alarm,
            late_strikes: npc.late_strikes,
            is_fired: npc.is_fired,
        })))
    }

    pub async fn phone_alarm(&self, public_ip: &str, user: &str) -> Result<Option<PhoneAlarm>> {
        let Some(router) = self.networks.find_router_at(public_ip).await? else {
            return Ok(None);
        };
        let npc = self.npcs.npc_in_network(router.network, user).await?;
        let npc = match npc {
            Some(npc) if self.npcs.has_smartphone(router.network, npc.person).await? => npc,
            _ => {
                return Ok(Some(PhoneAlarm {
                    config: AlarmConfig {
                        is_deleted: true,
                        ..AlarmConfig::default()
                    },
                    late_strikes: 0,
                    is_fired: false,
                }));
            }
        };

        if npc.is_late_to_work(self.world.time_seconds()).is_complete {
            self.reset_npc_lateness(&npc).await?;
        }

        let mut npc = self.npcs.npc(npc.person).await?.unwrap_or(npc);

        npc.alarm.show_default_time(npc.schedule.work1_start());

        Ok(Some(PhoneAlarm {
            config: npc.alarm,
            late_strikes: npc.late_strikes,
            is_fired: npc.is_fired,
        }))
    }
}
