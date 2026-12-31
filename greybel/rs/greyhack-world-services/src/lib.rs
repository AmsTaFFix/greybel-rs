#![deny(clippy::await_holding_refcell_ref)]

pub mod model;
pub mod objects;
pub mod routes;
pub mod services;
pub mod storage;

use std::rc::Rc;

use greyhack_world_core::WorldRef;
use greyhack_world_effects::Routine;
use greyhack_world_modules::{Module, Registry};
use greyhack_world_storage::DomainSchema;
pub use model::*;
pub use objects::{AptClientHandle, ServiceHandle, ServiceRef};
pub use services::*;
use storage::AptRepository;

#[derive(Clone)]
pub struct ServicesModule {
    pub apt: Rc<Apt>,
    pub control: Rc<ServiceControl>,
    pub installer: Rc<InstallService>,
    pub restart_routine: Rc<ServiceRestart>,
}

impl ServicesModule {
    fn new(registry: &Rc<Registry>) -> Self {
        let world: &WorldRef = registry.world();
        let scheduler = registry.scheduler();
        let repositories = Rc::new(AptRepository::new(world.db().clone()));
        let installer = Rc::new(InstallService::new(
            registry.request(),
            registry.request(),
            registry.request(),
            registry.request(),
            registry.request(),
        ));
        let apt = Rc::new(Apt::new(
            repositories,
            registry.request(),
            registry.request(),
            registry.request(),
            registry.request(),
        ));
        let control = Rc::new(ServiceControl::new(
            registry.request(),
            registry.request(),
            registry.request(),
            registry.request(),
        ));

        Self {
            apt,
            control,
            installer,
            restart_routine: Rc::new(ServiceRestart::new(world, registry.request(), scheduler)),
        }
    }

    #[must_use]
    pub fn schema() -> DomainSchema {
        DomainSchema::new(
            <Self as Module>::NAME,
            [storage::schema::software::GROUP, ServiceRestart::tables()],
        )
        .with_dependencies(&["core"])
    }
}

impl Module for ServicesModule {
    const NAME: &'static str = "services";

    fn register(registry: &Rc<Registry>) -> Self {
        let module = Self::new(registry);

        registry.register_routine(module.restart_routine.clone());
        registry.register_schema(Self::schema());
        registry.register_service(Rc::new(module.clone()));
        registry.register_service(module.apt.clone());
        registry.register_service(module.control.clone());
        registry.register_service(module.installer.clone());
        registry.register_service(module.restart_routine.clone());

        module
    }
}
