use greyhack_behaviour::{
    FileKind, LogAction, MAX_PASSIVE_TRACES, PASSIVE_BOUNCE_MS, PASSIVE_NEXT_ADMIN_MS,
    PassiveStage, SYSTEM_LOG_PATH, SystemLog, calculate_passive_trace_delay_ms,
    has_admin_requeue_capacity, is_trace_trigger, to_world_seconds,
};
use greyhack_world_core::{ComputerId, Result, TraceKind};

use crate::{PassiveState, PassiveTraceRoutine, TraceService};

impl TraceService {
    pub async fn add_passive_trace(&self, remote: ComputerId) -> Result<bool> {
        if !self.computers.has_computer(remote).await? || self.has_trace_protection(remote).await? {
            return Ok(false);
        }

        let queue = self.traces.passive_traces().await?;

        if queue.len() >= MAX_PASSIVE_TRACES || queue.contains(&remote) {
            return Ok(false);
        }

        self.traces.push_passive_trace(remote).await?;

        let state = self.traces.passive_state().await?;

        if !state.is_active {
            self.start_passive_trace_loop().await?;
        }

        Ok(true)
    }

    pub async fn stop_passive_traces(&self) -> Result<()> {
        PassiveTraceRoutine::stop_with(&self.world, &self.scheduler).await?;

        self.reset_passive_traces().await
    }

    pub async fn run_passive_trace(&self) -> Result<()> {
        let state = self.traces.passive_state().await?;

        if !state.is_active {
            return Ok(());
        }

        match state.stage {
            PassiveStage::Wait => self.inspect_passive_head().await,
            PassiveStage::Read => self.read_passive_log().await,
            PassiveStage::Bounce => self.bounce_passive_trace(&state).await,
        }
    }
}

impl TraceService {
    pub async fn reset_passive_traces(&self) -> Result<()> {
        self.traces.clear_passive_traces().await?;

        self.traces
            .set_passive_state(&PassiveState::default())
            .await
    }

    pub async fn start_passive_trace_loop(&self) -> Result<()> {
        self.traces
            .set_passive_state(&PassiveState {
                is_active: true,
                stage: PassiveStage::Wait,
                ..PassiveState::default()
            })
            .await?;
        PassiveTraceRoutine::schedule_with(
            &self.world,
            &self.scheduler,
            self.world.time_seconds() + to_world_seconds(PASSIVE_NEXT_ADMIN_MS),
        )
        .await?;

        Ok(())
    }

    pub async fn advance_passive_queue(&self) -> Result<()> {
        if self.traces.passive_traces().await?.is_empty() {
            return self.reset_passive_traces().await;
        }

        self.start_passive_trace_loop().await
    }

    pub async fn inspect_passive_head(&self) -> Result<()> {
        let Some(head) = self.traces.passive_traces().await?.first().copied() else {
            return self.reset_passive_traces().await;
        };
        let admin = self.resolve_trace_admin(head).await?;
        let Some((_, admin_experience, _)) = admin.filter(|(admin, _, _)| {
            admin.online && !admin.is_dead_or_fired(self.world.time_seconds())
        }) else {
            self.traces.remove_passive_trace(head).await?;

            if has_admin_requeue_capacity(self.traces.passive_traces().await?.len()) {
                self.traces.push_passive_trace(head).await?;
            }

            return self.advance_passive_queue().await;
        };

        if self.read_system_log(head).await?.is_none() {
            return self.finish_passive_trace(head, false).await;
        }

        self.traces
            .set_passive_state(&PassiveState {
                is_active: true,
                stage: PassiveStage::Read,
                ..PassiveState::default()
            })
            .await?;
        PassiveTraceRoutine::schedule_with(
            &self.world,
            &self.scheduler,
            self.world.time_seconds()
                + to_world_seconds(calculate_passive_trace_delay_ms(admin_experience)),
        )
        .await?;

        Ok(())
    }

    pub async fn read_passive_log(&self) -> Result<()> {
        let Some(head) = self.traces.passive_traces().await?.first().copied() else {
            return self.reset_passive_traces().await;
        };
        let Some(log) = self.read_system_log(head).await? else {
            return self.finish_passive_trace(head, false).await;
        };
        let token = self.player_token_trace().await?;
        let player = self.computers.logs.player_net_id();
        let Some((_, admin_experience, kind)) = self.resolve_trace_admin(head).await? else {
            return self.finish_passive_trace(head, false).await;
        };
        let is_close_only =
            log.content_log.len() == 1 && log.content_log[0].action == LogAction::Close;
        let Some(entry) = log.content_log.iter().rev().find(|entry| {
            !entry.tutorial
                && (is_close_only || is_trace_trigger(kind, admin_experience, entry.action))
                && entry.player_net_id == player
                && entry.token_trace == token
        }) else {
            return self.finish_passive_trace(head, false).await;
        };
        let source_ip = self.networks.topology.read_public_ip(head).await?;

        self.traces
            .set_passive_state(&PassiveState {
                is_active: true,
                stage: PassiveStage::Bounce,
                source_ip,
                target_ip: entry.ip.clone(),
                origin: Some(head),
            })
            .await?;
        PassiveTraceRoutine::schedule_with(
            &self.world,
            &self.scheduler,
            self.world.time_seconds() + to_world_seconds(PASSIVE_BOUNCE_MS),
        )
        .await?;

        Ok(())
    }

    pub async fn bounce_passive_trace(&self, state: &PassiveState) -> Result<()> {
        let Some(head) = self.traces.passive_traces().await?.first().copied() else {
            return self.reset_passive_traces().await;
        };
        let Some(router) = self.networks.find_router_at(&state.target_ip).await? else {
            return self.finish_passive_trace(head, false).await;
        };
        let Some(log) = self.read_system_log(router.id.computer()).await? else {
            return self.finish_passive_trace(head, false).await;
        };
        let token = self.player_token_trace().await?;
        let player = self.computers.logs.player_net_id();
        let Some(entry) = log.find_traceable_bounce(&state.source_ip, &player, &token) else {
            return self.finish_passive_trace(head, false).await;
        };
        let lan = self
            .networks
            .topology
            .find_device(router.network, &entry.ip)
            .await?;

        if lan == Some(self.world.player()) {
            self.traces
                .set_token_generation(self.traces.token_generation().await? + 1)
                .await?;

            if let Some(origin) = state.origin {
                self.apply_strike(origin, TraceKind::Passive).await?;
            }

            return self.finish_passive_trace(head, true).await;
        }

        let Some(lan) = lan else {
            return self.finish_passive_trace(head, false).await;
        };
        let Some(lan_log) = self.read_system_log(lan).await? else {
            return self.finish_passive_trace(head, false).await;
        };
        let Some(next_entry) = lan_log.find_traceable_bounce(&state.source_ip, &player, &token)
        else {
            return self.finish_passive_trace(head, true).await;
        };

        self.traces
            .set_passive_state(&PassiveState {
                is_active: true,
                stage: PassiveStage::Bounce,
                source_ip: state.target_ip.clone(),
                target_ip: next_entry.ip.clone(),
                origin: state.origin,
            })
            .await?;
        PassiveTraceRoutine::schedule_with(
            &self.world,
            &self.scheduler,
            self.world.time_seconds() + to_world_seconds(PASSIVE_BOUNCE_MS),
        )
        .await?;

        Ok(())
    }

    pub async fn finish_passive_trace(&self, head: ComputerId, is_complete: bool) -> Result<()> {
        if is_complete {
            return self.reset_passive_traces().await;
        }

        self.traces.remove_passive_trace(head).await?;

        self.advance_passive_queue().await
    }

    pub async fn read_system_log(&self, computer: ComputerId) -> Result<Option<SystemLog>> {
        let Some(file) = self
            .files
            .lookup
            .find_file(computer, SYSTEM_LOG_PATH, false)
            .await?
        else {
            return Ok(None);
        };
        let Some(data) = file.data() else {
            return Ok(None);
        };

        if data.kind != FileKind::SystemLog || data.content.is_empty() {
            return Ok(None);
        }

        Ok(SystemLog::parse(&data.content))
    }
}
