#![deny(clippy::await_holding_refcell_ref)]

pub mod routes;
pub mod services;

use std::rc::Rc;

use greyhack_world_core::WorldRef;
use greyhack_world_modules::{Module, Registry};
use greyhack_world_storage::DomainSchema;
pub use services::build::{BuildFailure, BuildService, BuiltSource, ImportFailure};
pub use services::connect::{
    ConnectionService, Encryption, EncryptionScript, ServiceOpenResult, ServiceRequest,
};
pub use services::launch::{
    Launch, LaunchFailure, LaunchService, LaunchedProgram, TerminalFailure, TerminalProgram,
};
pub use services::program_end::ShellService;
pub use services::{build, connect, launch, program_end};

#[derive(Clone)]
pub struct ShellModule {
    pub shells: Rc<ShellService>,
    pub launches: Rc<LaunchService>,
    pub builds: Rc<BuildService>,
    pub connections: Rc<ConnectionService>,
}

impl ShellModule {
    fn new(registry: &Rc<Registry>) -> Self {
        let world: &WorldRef = registry.world();

        Self {
            shells: Rc::new(ShellService::new(
                registry.request(),
                registry.request(),
                registry.request(),
            )),
            launches: Rc::new(LaunchService::new(
                world,
                registry.request(),
                registry.request(),
                registry.request(),
            )),
            builds: Rc::new(BuildService::new(
                world,
                registry.request(),
                registry.request(),
                registry.request(),
                registry.request(),
            )),
            connections: Rc::new(ConnectionService::new(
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

impl Module for ShellModule {
    const NAME: &'static str = "shell";

    fn register(registry: &Rc<Registry>) -> Self {
        let module = Self::new(registry);

        registry.register_schema(Self::schema());
        registry.register_service(Rc::new(module.clone()));
        registry.register_service(module.shells.clone());
        registry.register_service(module.launches.clone());
        registry.register_service(module.builds.clone());
        registry.register_service(module.connections.clone());

        module
    }
}
