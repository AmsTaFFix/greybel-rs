use greyhack_behaviour::{
    LogAction, NetworkKind, add_strike, calculate_active_trace_end, derive_token_trace,
    is_trace_trigger,
};
use greyhack_world_core::{ComputerId, Result, TraceKind};
use greyhack_world_npcs::Npc;

use crate::StrikeEvent;
use crate::model::ActiveTrace;

impl TraceService {
    pub async fn player_token_trace(&self) -> Result<String> {
        Ok(derive_token_trace(
            self.world.seed(),
            self.traces.token_generation().await?,
        ))
    }

    pub async fn active_traces(&self) -> Result<Vec<ActiveTrace>> {
        self.traces.active_traces().await
    }

    pub async fn passive_traces(&self) -> Result<Vec<ComputerId>> {
        self.traces.passive_traces().await
    }

    pub async fn strikes(&self) -> Result<u8> {
        self.traces.strikes().await
    }

    pub async fn has_trace_protection(&self, remote: ComputerId) -> Result<bool> {
        let Some(row) = self.computers.find_computer(remote).await? else {
            return Ok(false);
        };
        let Some((owner, _)) = self.guilds.company_majority_owner(row.network).await? else {
            return Ok(false);
        };

        if self.guilds.is_player_guild_account(&owner).await? {
            return Ok(true);
        }

        let account = match self.npcs.person_on(self.world.player()).await? {
            Some(person) => self.bank.bank_number(person).await?.unwrap_or_default(),
            None => String::new(),
        };

        Ok(owner == account)
    }

    pub async fn resolve_trace_admin(
        &self,
        remote: ComputerId,
    ) -> Result<Option<(Npc, u32, NetworkKind)>> {
        let Some(row) = self.computers.find_computer(remote).await? else {
            return Ok(None);
        };

        if row.network_kind.is_player_network() {
            return Ok(None);
        }

        let (Some(person), Some(admin)) = (
            self.npcs.network_admin_person(row.network).await?,
            self.npcs.network_admin(row.network).await?,
        ) else {
            return Ok(None);
        };

        Ok(self
            .npcs
            .npc(person)
            .await?
            .map(|npc| (npc, u32::from(admin.pc_experience), row.network_kind)))
    }

    pub async fn trace_action(
        &self,
        remote: ComputerId,
        bounces: u32,
        action: LogAction,
        terminal: u64,
    ) -> Result<bool> {
        let Some((admin, _, _)) = self.resolve_trace_admin(remote).await? else {
            return Ok(false);
        };

        if !admin.online || admin.is_dead_or_fired(self.world.time_seconds()) {
            return Ok(false);
        }

        self.start_active_trace(remote, bounces, action, terminal)
            .await
    }

    pub async fn trace_connection(&self, remote: ComputerId) -> Result<bool> {
        let Some(row) = self.computers.find_computer(remote).await? else {
            return Ok(false);
        };

        if row.network_kind.is_player_network() {
            return Ok(false);
        }

        self.add_passive_trace(remote).await
    }

    pub async fn start_active_trace(
        &self,
        remote: ComputerId,
        bounces: u32,
        action: LogAction,
        terminal: u64,
    ) -> Result<bool> {
        if self.has_trace_protection(remote).await? {
            return Ok(false);
        }

        let Some((admin, admin_experience, kind)) = self.resolve_trace_admin(remote).await? else {
            return Ok(false);
        };

        if admin.is_dead_or_fired(self.world.time_seconds())
            || !is_trace_trigger(kind, admin_experience, action)
        {
            return Ok(false);
        }

        if self.traces.active_traces().await?.iter().any(|trace| {
            trace.terminal == terminal && trace.admin == admin.person && trace.computer == remote
        }) {
            return Ok(false);
        }

        let end_time =
            calculate_active_trace_end(self.world.time_seconds(), bounces, admin_experience);
        let trace = self
            .traces
            .insert_active_trace(remote, admin.person, terminal, end_time.unwrap_or(u64::MAX))
            .await?;

        if let Some(end_time) = end_time {
            crate::ActiveTraceRoutine::schedule_with(&self.world, &self.scheduler, end_time, trace)
                .await?;
        }

        Ok(true)
    }

    pub async fn cancel_active_traces(&self, terminals: &[u64]) -> Result<()> {
        for trace in self.traces.active_traces().await? {
            if !terminals.contains(&trace.terminal) {
                continue;
            }

            self.remove_active_trace(&trace).await?;
            self.add_passive_trace(trace.computer).await?;
        }

        Ok(())
    }

    pub async fn remove_active_trace(&self, trace: &ActiveTrace) -> Result<()> {
        if let Some(routine) = self.traces.active_trace_routine(trace.id).await? {
            self.scheduler
                .cancel(&self.world.db().connection(), routine)
                .await?;
        }

        self.traces.remove_active_trace(trace.id).await
    }

    pub async fn run_active_trace(&self, trace: crate::TraceId) -> Result<()> {
        let Some(trace) = self.traces.active_trace(trace).await? else {
            return Ok(());
        };

        self.traces.remove_active_trace(trace.id).await?;
        self.stop_passive_traces().await?;

        self.apply_strike(trace.computer, TraceKind::Active).await
    }

    pub async fn set_strikes(&self, strikes: u8) -> Result<()> {
        self.traces.set_strikes(strikes).await
    }

    pub async fn strike_player(&self, remote: ComputerId, trace: TraceKind) -> Result<()> {
        self.apply_strike(remote, trace).await
    }

    pub async fn apply_strike(&self, remote: ComputerId, trace: TraceKind) -> Result<()> {
        let strikes = add_strike(self.traces.strikes().await?);

        self.traces.set_strikes(strikes.count).await?;
        self.world.events().publish(StrikeEvent {
            computer: remote,
            trace,
            strikes: strikes.visible,
        });

        Ok(())
    }
}

pub struct TraceService {
    pub(crate) world: greyhack_world_core::WorldRef,
    pub(crate) traces: std::rc::Rc<crate::storage::TraceRepository>,
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) guilds: greyhack_world_modules::Dep<greyhack_world_guilds::GuildService>,
    pub(crate) npcs: greyhack_world_modules::Dep<greyhack_world_npcs::NpcService>,
    pub(crate) bank: greyhack_world_modules::Dep<greyhack_world_economy::Bank>,
    pub(crate) scheduler: std::rc::Rc<greyhack_world_effects::Scheduler>,
}

impl TraceService {
    pub(crate) fn new(
        registry: &std::rc::Rc<greyhack_world_modules::Registry>,
        traces: std::rc::Rc<crate::storage::TraceRepository>,
    ) -> Self {
        Self {
            world: registry.world::<greyhack_world_core::WorldRef>().clone(),
            traces,
            computers: registry.request(),
            files: registry.request(),
            networks: registry.request(),
            guilds: registry.request(),
            npcs: registry.request(),
            bank: registry.request(),
            scheduler: registry.scheduler(),
        }
    }
}
