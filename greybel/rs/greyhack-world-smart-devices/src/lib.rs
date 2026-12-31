#![deny(clippy::await_holding_refcell_ref)]

pub mod model;
pub mod objects;
pub mod routes;
pub mod services;
pub mod storage;

use std::rc::Rc;

use greyhack_world_core::WorldRef;
use greyhack_world_modules::{Module, Registry};
use greyhack_world_storage::DomainSchema;
pub use model::{CameraFeed, CameraNpc, LocatedVehicle, TrafficNet, TrafficState};
pub use objects::{ObjectTableExt, SmartApplianceHandle, TrafficNetHandle};
pub use services::{
    ApplianceFailure, ApplianceService, Cctv, CctvFailure, Traffic, TrafficFailure,
};
use storage::SmartDeviceRepository;

#[derive(Clone)]
pub struct SmartDevicesModule {
    pub appliances: Rc<ApplianceService>,
    pub traffic: Rc<Traffic>,
    pub cctv: Rc<Cctv>,
}

impl SmartDevicesModule {
    fn new(registry: &Rc<Registry>) -> Self {
        let world: &WorldRef = registry.world();
        let smart_devices = Rc::new(SmartDeviceRepository::new(world.db().clone()));
        let appliances = Rc::new(ApplianceService::new(
            world,
            smart_devices.clone(),
            registry.request(),
            registry.request(),
        ));
        let traffic = Rc::new(Traffic::new(registry, smart_devices.clone()));
        let cctv = Rc::new(Cctv::new(
            world,
            smart_devices,
            registry.request(),
            registry.request(),
            registry.request(),
        ));

        Self {
            appliances,
            traffic,
            cctv,
        }
    }

    #[must_use]
    pub fn schema() -> DomainSchema {
        DomainSchema::new(<Self as Module>::NAME, [storage::schema::GROUP])
            .with_dependencies(&["core"])
    }
}

impl Module for SmartDevicesModule {
    const NAME: &'static str = "smart-devices";

    fn register(registry: &Rc<Registry>) -> Self {
        let module = Self::new(registry);

        registry.register_capability::<dyn greyhack_world_core::PersistentState>(
            module.traffic.clone(),
        );
        registry.register_schema(Self::schema());
        registry.register_service(Rc::new(module.clone()));
        registry.register_service(module.appliances.clone());
        registry.register_service(module.traffic.clone());
        registry.register_service(module.cctv.clone());

        module
    }
}
