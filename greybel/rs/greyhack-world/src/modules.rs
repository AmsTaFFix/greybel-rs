use std::rc::Rc;

use greyhack_world_core::{CoreModule, WorldRef};
use greyhack_world_creation::CreationModule;
use greyhack_world_economy::EconomyModule;
use greyhack_world_guilds::GuildModule;
use greyhack_world_intrusion::IntrusionModule;
use greyhack_world_libraries::LibraryModule;
use greyhack_world_modules::{Assembly, Module, Registry};
use greyhack_world_npcs::NpcModule;
use greyhack_world_player::PlayerModule;
use greyhack_world_services::ServicesModule;
use greyhack_world_shell::ShellModule;
use greyhack_world_smart_devices::SmartDevicesModule;
use greyhack_world_traces::TracesModule;

pub struct ModuleSet {
    pub core: Rc<CoreModule>,
    pub economy: Rc<EconomyModule>,
    pub npcs: NpcModule,
    pub guilds: GuildModule,
    pub traces: TracesModule,
    pub services: Rc<ServicesModule>,
    pub intrusion: IntrusionModule,
    pub smart_devices: SmartDevicesModule,
    pub libraries: LibraryModule,
    pub shell: ShellModule,
    pub creation: CreationModule,
    pub player: PlayerModule,
    pub routines: Rc<crate::routines::RoutineService>,
}

pub struct WorldAssembly {
    pub modules: Rc<ModuleSet>,
    pub assembly: Assembly,
    pub registry: Rc<Registry>,
}

pub fn assemble(world: &WorldRef) -> WorldAssembly {
    let registry = Rc::new(Registry::new(world.clone()));

    let core = CoreModule::register(&registry);

    registry.register_routes(greyhack_world_core::routes::register::<crate::World>);

    let economy = Rc::new(EconomyModule::register(&registry));

    registry.register_routes(greyhack_world_economy::routes::register::<crate::World>);

    let npcs = NpcModule::register(&registry);

    registry.register_routes(greyhack_world_npcs::routes::register::<crate::World>);

    let guilds = GuildModule::register(&registry);

    registry.register_routes(greyhack_world_guilds::routes::register::<crate::World>);

    let traces = TracesModule::register(&registry);

    let services = Rc::new(ServicesModule::register(&registry));

    registry.register_routes(greyhack_world_services::routes::register::<crate::World>);

    let intrusion = IntrusionModule::register(&registry);

    registry.register_routes(greyhack_world_intrusion::routes::register::<crate::World>);

    let smart_devices = SmartDevicesModule::register(&registry);

    registry.register_routes(greyhack_world_smart_devices::routes::register::<crate::World>);

    let libraries = LibraryModule::register(&registry);

    registry.register_routes(greyhack_world_libraries::routes::register::<crate::World>);

    let shell = ShellModule::register(&registry);

    registry.register_routes(greyhack_world_shell::routes::register::<crate::World>);

    let creation = CreationModule::register(&registry);

    registry.register_routes(greyhack_world_creation::routes::register::<crate::World>);
    registry.register_routes(crate::routes::register);

    let player = PlayerModule::register(&registry);

    registry.register_routes(greyhack_world_player::routes::register::<crate::World>);

    let routines = Rc::new(crate::routines::RoutineService::new(
        world,
        Rc::new(crate::storage::RoutineRepository::new(
            world.db().clone(),
            registry.scheduler(),
        )),
        registry.scheduler(),
    ));

    registry.register_capability::<dyn greyhack_world_effects::WorkOwner>(routines.clone());
    registry.register_service(routines.clone());

    let modules = Rc::new(ModuleSet {
        core: Rc::new(core),
        economy,
        npcs,
        guilds,
        traces,
        services,
        intrusion,
        smart_devices,
        libraries,
        shell,
        creation,
        player,
        routines,
    });
    let assembly = registry.assembly();

    WorldAssembly {
        modules,
        assembly,
        registry,
    }
}
