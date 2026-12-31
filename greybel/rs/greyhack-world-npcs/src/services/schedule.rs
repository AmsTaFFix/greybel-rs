use greyhack_behaviour::{FORCED_LOGIN_SECONDS, NpcSchedule};
use greyhack_world_core::{ComputerId, PersonId, Result};

use crate::{NetworkRestoration, Npc, NpcLoginCapture, NpcSwitch};

impl ScheduleService {
    pub async fn set_npc_login(&self, npc: PersonId, online: bool) -> Result<()> {
        self.npcs.npcs.set_npc_online(npc, online).await
    }

    pub async fn set_npc_forced_login(&self, npc: PersonId, until: Option<u64>) -> Result<()> {
        let Some(mut row) = self.npcs.npc(npc).await? else {
            return Ok(());
        };

        row.forced_login_until = until;
        self.npcs.save_npc_job(&row).await?;

        NpcSwitch::reschedule_with(&self.world, &self.scheduler, npc, self.world.time_seconds())
            .await
    }

    /// Grey Hack `Persona.ProcesaIngenieraSocial`.
    pub async fn process_social_engineering_attempt(
        &self,
        computer: ComputerId,
        user: &str,
    ) -> Result<()> {
        let npc = self.npcs.npc_on_computer(computer, user).await?;

        if npc
            .as_ref()
            .is_some_and(|npc| npc.is_dead(self.world.time_seconds()))
        {
            return Ok(());
        }

        self.login_capture.record_npc_login(computer, user).await?;

        match npc {
            Some(npc) if !npc.is_logged(self.world.time_seconds()) => {
                self.force_npc_login(&npc).await
            }
            _ => Ok(()),
        }
    }

    pub async fn force_npc_login(&self, npc: &Npc) -> Result<()> {
        let mut row = npc.clone();

        row.forced_login_until = Some(self.world.time_seconds() + FORCED_LOGIN_SECONDS);
        self.npcs.save_npc_job(&row).await?;

        if self.npcs.is_network_admin(row.person).await? {
            self.restores.restore_admin_network(row.computer).await?;
        }

        NpcSwitch::reschedule_with(
            &self.world,
            &self.scheduler,
            row.person,
            self.world.time_seconds(),
        )
        .await
    }

    pub async fn set_npc_schedule(&self, npc: PersonId, schedule: NpcSchedule) -> Result<()> {
        let Some(mut row) = self.npcs.npc(npc).await? else {
            return Ok(());
        };

        row.schedule = schedule;

        self.npcs.save_npc_job(&row).await
    }

    pub async fn reset_npc_lateness(&self, npc: &Npc) -> Result<()> {
        let mut npc = npc.clone();
        let is_dismissal_due = npc.reset_late_to_work();

        self.npcs.save_npc_job(&npc).await?;

        if is_dismissal_due {
            self.jobs.fire(&npc).await?;
        }

        Ok(())
    }
}

pub struct ScheduleService {
    pub(crate) world: greyhack_world_core::WorldRef,
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) npcs: greyhack_world_modules::Dep<crate::NpcService>,
    pub(crate) jobs: greyhack_world_modules::Dep<crate::JobService>,
    pub(crate) restores: greyhack_world_modules::Dep<dyn NetworkRestoration>,
    pub(crate) login_capture: greyhack_world_modules::Dep<dyn NpcLoginCapture>,
    pub(crate) scheduler: std::rc::Rc<greyhack_world_effects::Scheduler>,
}

impl ScheduleService {
    pub(crate) fn new(
        world: &greyhack_world_core::WorldRef,
        registry: &std::rc::Rc<greyhack_world_modules::Registry>,
        scheduler: std::rc::Rc<greyhack_world_effects::Scheduler>,
    ) -> Self {
        Self {
            world: world.clone(),
            computers: registry.request(),
            networks: registry.request(),
            npcs: registry.request(),
            jobs: registry.request(),
            restores: registry.request(),
            login_capture: registry.request(),
            scheduler,
        }
    }
}
