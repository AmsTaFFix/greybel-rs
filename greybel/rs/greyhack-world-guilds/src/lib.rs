#![deny(clippy::await_holding_refcell_ref)]

pub mod model;
pub mod routes;
pub mod services;
pub mod storage;

use std::rc::Rc;

use greyhack_world_core::WorldRef;
use greyhack_world_modules::{Module, Registry};
use greyhack_world_storage::DomainSchema;
pub use model::{
    AdminRestoreFailure, CompanyLayout, CrownRankState, CrownShieldFailure, CrownState, Guild,
    GuildAbsence, GuildDraft, GuildFailure, GuildId, GuildLayout, GuildsLayout, Stake,
};
pub use services::{FloodClearance, GuildService};
use storage::GuildRepository;

#[derive(Clone)]
pub struct GuildModule {
    pub guilds: Rc<GuildService>,
}

impl GuildModule {
    fn new(registry: &Rc<Registry>) -> Self {
        let world: &WorldRef = registry.world();
        let db = world.db().clone();
        let guild_repository = Rc::new(GuildRepository::new(db));
        let guilds = Rc::new(GuildService::new(
            world,
            guild_repository,
            registry.request(),
            registry.request(),
            registry.request(),
        ));

        Self { guilds }
    }

    #[must_use]
    pub fn schema() -> DomainSchema {
        DomainSchema::new(<Self as Module>::NAME, [storage::schema::GROUP])
            .with_dependencies(&["core"])
    }
}

impl Module for GuildModule {
    const NAME: &'static str = "guilds";

    fn register(registry: &Rc<Registry>) -> Self {
        let module = Self::new(registry);

        registry.register_async_subscriber({
            let guilds = module.guilds.clone();

            move |_: &greyhack_world_core::ClockAdvance| {
                let guilds = guilds.clone();

                Box::pin(async move {
                    guilds
                        .update_crown_leaderboard()
                        .await
                        .map_err(greyhack_world_effects::EventError::new)
                })
            }
        });
        registry.register_async_subscriber({
            let guilds = module.guilds.clone();

            move |_: &greyhack_world_core::ClockAdvanceEnd| {
                let guilds = guilds.clone();

                Box::pin(async move {
                    guilds
                        .update_crown_leaderboard()
                        .await
                        .map_err(greyhack_world_effects::EventError::new)
                })
            }
        });
        registry.register_async_subscriber({
            let guilds = module.guilds.clone();

            move |event: &greyhack_world_npcs::AdminArrival| {
                let guilds = guilds.clone();

                Box::pin(async move {
                    guilds
                        .mark_company_admin_arrival(event.network)
                        .await
                        .map_err(greyhack_world_effects::EventError::new)
                })
            }
        });
        registry.register_async_subscriber({
            let guilds = module.guilds.clone();

            move |event: &greyhack_world_npcs::AdminAbsence| {
                let guilds = guilds.clone();

                Box::pin(async move {
                    guilds
                        .apply_admin_absence_penalty(event.network)
                        .await
                        .map_err(greyhack_world_effects::EventError::new)
                })
            }
        });
        registry.register_async_subscriber({
            let guilds = module.guilds.clone();

            move |event: &greyhack_world_npcs::NpcJobChange| {
                let guilds = guilds.clone();

                Box::pin(async move {
                    guilds
                        .sync_company_market(event.network)
                        .await
                        .map_err(greyhack_world_effects::EventError::new)
                })
            }
        });
        registry.register_schema(Self::schema());
        registry.register_service(Rc::new(module.clone()));
        registry.register_service(module.guilds.clone());

        module
    }
}
