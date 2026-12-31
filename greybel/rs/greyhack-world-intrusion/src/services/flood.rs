use greyhack_world_core::{ComputerId, Result};
use greyhack_world_effects::WorkId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flood {
    Reboot,
    Active(WorkId),
    Shield,
}

impl FloodService {
    pub async fn flood(&self, computer: ComputerId, origin: &str, threshold: u32) -> Result<Flood> {
        let (work, counted_flag) = self.subscribers.insert_flood(computer, origin).await?;

        if counted_flag && self.subscribers.flood_count(computer).await? >= threshold {
            self.subscribers.clear_floods(computer).await?;
            self.computers.processes.reboot(computer, true).await?;

            return Ok(Flood::Reboot);
        }

        Ok(Flood::Active(work))
    }

    pub async fn end<T: 'static>(&self, id: WorkId, result: T) -> Result<bool> {
        let present = self.subscribers.remove_flood(id).await?;

        if present {
            self.world.works().finish(id, result);
        }

        Ok(present)
    }

    pub async fn cancel(&self, id: WorkId) -> Result<bool> {
        let present = self.subscribers.remove_flood(id).await?;

        if present {
            self.world.works().cancel(id);
        }

        Ok(present)
    }
}

pub struct FloodService {
    pub(crate) world: greyhack_world_core::WorldRef,
    pub(crate) subscribers: std::rc::Rc<crate::storage::SubscriberRepository>,
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    pub(crate) jobs: greyhack_world_modules::Dep<greyhack_world_npcs::JobService>,
    pub(crate) guilds: greyhack_world_modules::Dep<greyhack_world_guilds::GuildService>,
}

impl FloodService {
    pub(crate) fn new(
        world: &greyhack_world_core::WorldRef,
        subscribers: std::rc::Rc<crate::storage::SubscriberRepository>,
        computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
        networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
        jobs: greyhack_world_modules::Dep<greyhack_world_npcs::JobService>,
        guilds: greyhack_world_modules::Dep<greyhack_world_guilds::GuildService>,
    ) -> Self {
        Self {
            world: world.clone(),
            subscribers,
            computers,
            networks,
            jobs,
            guilds,
        }
    }
}

impl greyhack_world_effects::WorkOwner for FloodService {
    fn cancel(&self, id: WorkId) -> greyhack_world_effects::WorkCancelFuture<'_> {
        Box::pin(async move {
            FloodService::cancel(self, id)
                .await
                .map_err(greyhack_world_effects::EventError::new)
        })
    }
}
