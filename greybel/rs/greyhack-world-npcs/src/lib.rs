#![deny(clippy::await_holding_refcell_ref)]

pub mod generation;
pub mod model;
pub mod objects;
pub mod routes;
pub mod routines;
pub mod services;
pub mod storage;

use std::rc::Rc;

use greyhack_world_core::WorldRef;
use greyhack_world_effects::Routine;
use greyhack_world_modules::{Dep, Module, Registry};
use greyhack_world_storage::DomainSchema;
pub use model::*;
pub use objects::{MailRef, MetaMailHandle, ObjectTableExt};
pub use routines::{NpcRoutineState, NpcSwitch};
pub use services::*;
use storage::{MailRepository, NetworkAdminRepository, NpcRepository};

#[derive(Clone)]
pub struct NpcModule {
    pub npcs: Rc<NpcService>,
    pub jobs: Rc<JobService>,
    pub schedules: Rc<ScheduleService>,
    pub mail: Rc<Mail>,
    pub switch: Rc<NpcSwitch>,
    pub(crate) smtp_access: Dep<dyn SmtpAccess>,
}

impl NpcModule {
    fn new(registry: &Rc<Registry>) -> Self {
        let world: &WorldRef = registry.world();
        let scheduler = registry.scheduler();
        let db = world.db().clone();
        let npcs = Rc::new(NpcRepository::new(db.clone()));
        let network_admins = Rc::new(NetworkAdminRepository::new(db.clone()));
        let mail = Rc::new(MailRepository::new(db, registry.request()));

        let mail_service = Rc::new(Mail::new(
            world,
            mail,
            npcs.clone(),
            network_admins.clone(),
            registry.request(),
            registry.request(),
            registry.request(),
        ));
        let npc_service = Rc::new(NpcService::new(
            world,
            NpcServiceSupport {
                npcs,
                network_admins,
                computers: registry.request(),
                files: registry.request(),
                mail: registry.request(),
                bank: registry.request(),
                scheduler: scheduler.clone(),
                network_creation: registry.request(),
            },
        ));
        let jobs = Rc::new(JobService::new(world, registry, scheduler.clone()));
        let schedules = Rc::new(ScheduleService::new(world, registry, scheduler.clone()));

        Self {
            npcs: npc_service,
            jobs,
            schedules,
            mail: mail_service,
            switch: Rc::new(NpcSwitch::new(world, registry.request(), scheduler)),
            smtp_access: registry.request(),
        }
    }

    #[must_use]
    pub fn schema() -> DomainSchema {
        DomainSchema::new(
            <Self as Module>::NAME,
            [
                storage::schema::mail::GROUP,
                storage::schema::npcs::GROUP,
                NpcSwitch::tables(),
                storage::schema::VOLATILE,
            ],
        )
        .with_dependencies(&["core"])
        .with_migrations(
            storage::schema::migrations::VERSION,
            storage::schema::migrations::MIGRATIONS,
        )
    }
}

impl Module for NpcModule {
    const NAME: &'static str = "npcs";

    fn register(registry: &Rc<Registry>) -> Self {
        let module = Self::new(registry);

        registry.register_service::<dyn greyhack_world_core::NpcState>(module.npcs.clone());
        registry
            .register_service::<dyn greyhack_world_core::NetworkAdminLookup>(module.npcs.clone());
        registry.register_routine(module.switch.clone());
        registry.register_schema(Self::schema());
        registry.register_service(Rc::new(module.clone()));
        registry.register_service(module.npcs.clone());
        registry.register_service(module.jobs.clone());
        registry.register_service(module.schedules.clone());
        registry.register_service(module.mail.clone());
        registry.register_service(module.switch.clone());

        module
    }
}
