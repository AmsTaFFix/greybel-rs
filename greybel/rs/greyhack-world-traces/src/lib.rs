#![deny(clippy::await_holding_refcell_ref)]

pub mod model;
pub mod routines;
pub mod services;
pub mod storage;

use std::rc::Rc;

use greyhack_world_core::{PlayerTraceService, Result, WorldRef};
use greyhack_world_effects::{BoxFuture, Routine};
use greyhack_world_modules::{Module, Registry};
use greyhack_world_storage::DomainSchema;
pub use model::{PassiveState, TraceId};
pub use routines::{ActiveTraceRoutine, PassiveTraceRoutine};
pub use services::{StrikeEvent, TraceService};
use storage::TraceRepository;

#[derive(Clone)]
pub struct TracesModule {
    pub traces: Rc<TraceService>,
    pub active: Rc<ActiveTraceRoutine>,
    pub passive: Rc<PassiveTraceRoutine>,
}

impl TracesModule {
    fn new(registry: &Rc<Registry>) -> Self {
        let world: &WorldRef = registry.world();
        let scheduler = registry.scheduler();
        let trace_repository = Rc::new(TraceRepository::new(world.db().clone()));
        let traces = Rc::new(TraceService::new(registry, trace_repository));

        Self {
            traces,
            active: Rc::new(ActiveTraceRoutine::new(
                world,
                registry.request(),
                scheduler.clone(),
            )),
            passive: Rc::new(PassiveTraceRoutine::new(
                world,
                registry.request(),
                scheduler,
            )),
        }
    }

    #[must_use]
    pub fn schema() -> DomainSchema {
        DomainSchema::new(
            <Self as Module>::NAME,
            [
                storage::schema::GROUP,
                ActiveTraceRoutine::tables(),
                PassiveTraceRoutine::tables(),
                storage::schema::VOLATILE,
            ],
        )
        .with_dependencies(&["core"])
    }
}

impl Module for TracesModule {
    const NAME: &'static str = "traces";

    fn register(registry: &Rc<Registry>) -> Self {
        let module = Self::new(registry);

        registry.register_service::<dyn PlayerTraceService>(module.traces.clone());
        registry.register_async_subscriber({
            let traces = module.traces.clone();

            move |event: &greyhack_world_core::TraceAction| {
                let traces = traces.clone();

                Box::pin(async move {
                    traces
                        .trace_action(event.remote, event.bounces, event.action, event.terminal)
                        .await
                        .map(|_| ())
                        .map_err(greyhack_world_effects::EventError::new)
                })
            }
        });
        registry.register_routine(module.active.clone());
        registry.register_routine(module.passive.clone());
        registry.register_schema(Self::schema());
        registry.register_service(Rc::new(module.clone()));
        registry.register_service(module.traces.clone());
        registry.register_service(module.active.clone());
        registry.register_service(module.passive.clone());

        module
    }
}

impl PlayerTraceService for TraceService {
    fn read_player_token_trace<'a>(&'a self, _: &'a WorldRef) -> BoxFuture<'a, Result<String>> {
        Box::pin(async move { self.player_token_trace().await })
    }
}
