#![deny(clippy::await_holding_refcell_ref)]

pub mod generation;
pub mod model;
mod network_creation;
pub mod objects;
pub mod routes;
pub mod services;

use std::rc::Rc;

pub use generation::{
    ComputerOptions, LanPlan, NetworkOptions, RepositoryDraft, WifiGenerator, add_player_libraries,
    assign_player_libraries, build_filesystem, create_system_processes, generate_kernel_router,
    generate_router_computer,
};
use greyhack_world_core::WorldRef;
use greyhack_world_modules::{Module, Registry};
use greyhack_world_storage::DomainSchema;
pub use model::{DeviceLayout, ForwardLayout, LanNodeLayout, NetworkLayout};
pub use objects::ObjectTableExt;
use services::zero_day::ZeroDayMissions;
pub use services::{MissionPlacementService, NetworkGenerationService, RestoreService};

#[derive(Clone)]
pub struct CreationModule {
    pub network_generation: Rc<NetworkGenerationService>,
    pub mission_placement: Rc<MissionPlacementService>,
    pub restores: Rc<RestoreService>,
    pub zero_day: Rc<ZeroDayMissions>,
}

impl CreationModule {
    fn new(registry: &Rc<Registry>) -> Self {
        let world: &WorldRef = registry.world();

        Self {
            mission_placement: Rc::new(MissionPlacementService::new(world, registry)),
            network_generation: Rc::new(NetworkGenerationService::new(registry)),
            restores: Rc::new(RestoreService::new(registry)),
            zero_day: Rc::new(ZeroDayMissions::new(
                world,
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
            )),
        }
    }

    #[must_use]
    pub fn schema() -> DomainSchema {
        DomainSchema::new(<Self as Module>::NAME, [])
    }
}

impl Module for CreationModule {
    const NAME: &'static str = "creation";

    fn register(registry: &Rc<Registry>) -> Self {
        let module = Self::new(registry);

        registry.register_service::<dyn greyhack_world_core::NetworkGeneration>(
            module.network_generation.clone(),
        );
        registry.register_service::<dyn greyhack_world_npcs::NetworkCreation>(
            module.network_generation.clone(),
        );
        registry.register_service::<dyn greyhack_world_npcs::NetworkRestoration>(
            module.restores.clone(),
        );
        registry.register_schema(Self::schema());
        registry.register_service(Rc::new(module.clone()));
        registry.register_service(module.network_generation.clone());
        registry.register_service(module.mission_placement.clone());
        registry.register_service(module.restores.clone());

        module
    }
}
