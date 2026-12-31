#![deny(clippy::await_holding_refcell_ref)]

pub mod generation;
pub mod model;
pub mod objects;
pub mod routes;
pub mod routines;
pub mod services;
pub mod storage;

use std::rc::Rc;

pub use generation::{LibraryGeneration, VersionTable, WeaknessContext};
use greyhack_world_core::WorldRef;
use greyhack_world_effects::Routine;
use greyhack_world_modules::{Module, Registry};
use greyhack_world_storage::DomainSchema;
pub use model::*;
pub use objects::{
    DebugLibraryHandle, KernelRef, LibraryRef, MetaLibHandle, MetaLibRef, MetaxploitHandle,
    MetaxploitRef, NetSessionHandle, NetSessionRef, ObjectTableExt,
};
pub use routines::LibraryCheck;
pub use services::debug::{DebugFailure, DebugLibraryPatch, DebugPayload, PartialObject};
pub use services::library_updates::LibraryReportFailure;
pub use services::library_versions::WeaknessReportFailure;
pub use services::metaxploit::rshell::{
    RshellClient, RshellClientFailure, RshellRemoveFailure, RshellServerFailure,
};
pub use services::metaxploit::scan::{LibraryScan, ZoneScan};
pub use services::report::{
    AttackResult, AttackReward, ExploitLog, ExploitOutcome, ExploitReport, UnmetRequirement,
};
pub use services::shop::failure::ExploitShopFailure;
pub use services::shop::purchase::ExploitPurchase;
pub use services::{
    DebugService, ExploitService, LibraryFileService, LibraryService, Metaxploit, OverflowService,
    ShopService, UpdateService, VersionService,
};
use storage::{
    DebugRepository, ExploitRepository, LibraryRepository, LibraryVersionRepository,
    ReverseShellRepository,
};

#[derive(Clone)]
pub struct LibraryModule {
    pub libraries: Rc<LibraryService>,
    pub generator: Rc<LibraryFileService>,
    pub versions: Rc<VersionService>,
    pub metaxploit: Rc<Metaxploit>,
    pub overflows: Rc<OverflowService>,
    pub exploits: Rc<ExploitService>,
    pub debug: Rc<DebugService>,
    pub shop: Rc<ShopService>,
    pub updates: Rc<UpdateService>,
    pub check: Rc<LibraryCheck>,
}

impl LibraryModule {
    fn new(registry: &Rc<Registry>) -> Self {
        let world: &WorldRef = registry.world();
        let scheduler = registry.scheduler();
        let db = world.db().clone();
        let libraries = Rc::new(LibraryRepository::new(
            db.clone(),
            registry.request(),
            registry.request(),
            registry.request(),
        ));
        let library_versions = Rc::new(LibraryVersionRepository::new(db.clone()));
        let exploits = Rc::new(ExploitRepository::new(db.clone()));
        let debug = Rc::new(DebugRepository::new(db.clone()));
        let reverse_shells = Rc::new(ReverseShellRepository::new(db));

        let library_service = Rc::new(LibraryService::new(libraries.clone()));
        let generator = Rc::new(LibraryFileService::new(
            libraries.clone(),
            registry.request(),
        ));
        let shop = Rc::new(ShopService::new(
            registry,
            exploits.clone(),
            libraries.clone(),
        ));
        let versions = Rc::new(VersionService::new(
            world,
            libraries.clone(),
            library_versions.clone(),
            registry.request(),
            registry.request(),
            registry.request(),
        ));
        let updates = Rc::new(UpdateService::new(
            world,
            libraries.clone(),
            library_versions,
            registry.request(),
            registry.request(),
            registry.request(),
            registry.request(),
            registry.request(),
        ));

        Self {
            libraries: library_service,
            generator: generator.clone(),
            versions: versions.clone(),
            metaxploit: Rc::new(Metaxploit::new(
                world,
                reverse_shells,
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
            )),
            overflows: Rc::new(OverflowService::new(registry)),
            exploits: Rc::new(ExploitService::new(exploits)),
            debug: Rc::new(DebugService::new(
                world,
                debug,
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
            )),
            shop,
            updates,
            check: Rc::new(LibraryCheck::new(world, registry.request(), scheduler)),
        }
    }

    #[must_use]
    pub fn schema() -> DomainSchema {
        DomainSchema::new(
            <Self as Module>::NAME,
            [
                storage::schema::GROUP,
                storage::schema::COUPONS,
                LibraryCheck::tables(),
                storage::schema::VOLATILE,
            ],
        )
        .with_dependencies(&["core"])
    }
}

impl Module for LibraryModule {
    const NAME: &'static str = "libraries";

    fn register(registry: &Rc<Registry>) -> Self {
        let module = Self::new(registry);

        registry.register_service::<dyn greyhack_world_core::LibraryVersionService>(
            module.generator.clone(),
        );
        registry.register_service::<dyn greyhack_world_intrusion::LibraryObjectAccess>(
            module.metaxploit.clone(),
        );
        registry.register_routine(module.check.clone());
        registry.register_schema(Self::schema());
        registry.register_service(module.check.clone());
        registry.register_service(Rc::new(module.clone()));
        registry.register_service(module.libraries.clone());
        registry.register_service(module.generator.clone());
        registry.register_service(module.versions.clone());
        registry.register_service(module.metaxploit.clone());
        registry.register_service(module.overflows.clone());
        registry.register_service(module.exploits.clone());
        registry.register_service(module.debug.clone());
        registry.register_service(module.shop.clone());
        registry.register_service(module.updates.clone());

        module
    }
}
