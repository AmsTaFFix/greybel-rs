mod budget;
mod cycle;
mod cycles;
mod deferred_jobs;
mod lifecycle;
mod local;
mod ticks;
mod trees;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use budget::BudgetTable;
use deferred_jobs::DeferredJob;
use duplex_channel::ChannelOptions;
use duplex_provider::{ListenError, Provider, ProviderChannel};
use duplex_scheduler::Clock;
use duplex_transport::{Driver, Transport};
use greyhack_world::World;
use greyhack_world_core::{ComputerId, Database, RebootEvent, WorldError};
use greyhack_world_effects::{WorkCompletion, WorkEnvelope};
use greyhack_world_programs::protocol::{GameServer, GameServerChannel, ProgramEnd};
use greyhack_world_programs::{ProgramTree, ProgramTreePool, TreeId};
use greyhack_world_router::PrintQueue;
pub use ticks::TickOptions;
use ticks::TickState;
use tokio::sync::{Mutex, MutexGuard};
use trees::TreeIndex;

use crate::connection::{self};

#[derive(Clone)]
pub struct WorldServer(Rc<ServerState>);

pub struct WorldView<'a>(MutexGuard<'a, ServerWorld>);

impl std::ops::Deref for WorldView<'_> {
    type Target = World;

    fn deref(&self) -> &World {
        self.0.world.as_ref()
    }
}

pub(crate) struct ServerState {
    /// Locked for an entire cycle including awaits; waiters are served in request order.
    pub(crate) world: Mutex<ServerWorld>,
    pub(crate) index: RefCell<TreeIndex>,
    pub(crate) trees: Rc<ProgramTreePool<ComputerId>>,
    pub(crate) routes: Rc<greyhack_world_router::RouteTable>,
    database: Option<Database>,
    failure: RefCell<Option<WorldError>>,
    clock: Rc<dyn Clock>,
    ticks: TickState,
    budgets: BudgetTable,
    pub(crate) prints: PrintQueue,
    program_ends: RefCell<Vec<(ProgramEnd, ConnectionChannel)>>,
    deferred_jobs: RefCell<HashMap<greyhack_world_effects::WorkId, DeferredJob>>,
    pending_envelopes: RefCell<Vec<WorkEnvelope>>,
    pending_reboots: RefCell<Vec<ComputerId>>,
}

pub(crate) struct ServerWorld {
    pub(crate) world: Rc<World>,
    pub(crate) trees: Rc<ProgramTreePool<ComputerId>>,
}

impl ServerWorld {
    pub(crate) fn tree(&self, key: TreeId) -> Option<std::cell::Ref<'_, ProgramTree<ComputerId>>> {
        self.trees.get(key)
    }

    pub(crate) fn tree_mut(
        &self,
        key: TreeId,
    ) -> Option<std::cell::RefMut<'_, ProgramTree<ComputerId>>> {
        self.trees.get_mut(key)
    }
}

impl WorldServer {
    pub async fn new(world: World, clock: Rc<dyn Clock>) -> greyhack_world_core::Result<Self> {
        Self::create(world, clock, None).await
    }

    async fn create(
        world: World,
        clock: Rc<dyn Clock>,
        database: Option<Database>,
    ) -> greyhack_world_core::Result<Self> {
        world.modules.economy.bank.restore_payments().await?;

        let trees = Rc::new(ProgramTreePool::default());

        let events = world.assembly.events.clone();
        let routes = world.assembly.routes.clone();
        let state = Rc::new(ServerState {
            trees: trees.clone(),
            routes,
            database,
            world: Mutex::new(ServerWorld {
                world: Rc::new(world),
                trees,
            }),
            index: RefCell::new(TreeIndex::default()),
            failure: RefCell::new(None),
            clock,
            ticks: TickState::default(),
            budgets: BudgetTable::default(),
            prints: PrintQueue::default(),
            program_ends: RefCell::new(Vec::new()),
            deferred_jobs: RefCell::new(HashMap::new()),
            pending_envelopes: RefCell::new(Vec::new()),
            pending_reboots: RefCell::new(Vec::new()),
        });

        events.subscribe({
            let state = Rc::downgrade(&state);

            move |event: &RebootEvent| {
                if let Some(state) = state.upgrade() {
                    state.trees.interrupt(event.computer);
                    state.pending_reboots.borrow_mut().push(event.computer);
                }
            }
        });
        events.subscribe({
            let state = Rc::downgrade(&state);

            move |event: &WorkCompletion| {
                if let Some(state) = state.upgrade()
                    && let Some(envelope) = event.take_envelope()
                {
                    state.pending_envelopes.borrow_mut().push(envelope);
                }
            }
        });
        events.subscribe(|_: &greyhack_world_traces::StrikeEvent| {});
        events.subscribe(|_: &greyhack_world_player::GameOverEvent| {});

        Ok(Self(state))
    }

    pub fn set_tick_options(&self, options: TickOptions) {
        self.0.ticks.options.set(options);
    }

    pub async fn tick(&self) {
        self.0.tick().await;
    }

    pub async fn with_database(
        world: World,
        database: Database,
        clock: Rc<dyn Clock>,
    ) -> greyhack_world_core::Result<Self> {
        world.save_into(&database).await?;

        Self::create(World::load(&database).await?, clock, Some(database)).await
    }

    pub async fn open(
        database: Database,
        clock: Rc<dyn Clock>,
    ) -> greyhack_world_core::Result<Self> {
        let world = World::load(&database).await?;

        Self::create(world, clock, Some(database)).await
    }

    #[must_use]
    pub fn database(&self) -> Option<&Database> {
        self.0.database.as_ref()
    }

    pub async fn save(&self) -> greyhack_world_core::Result<()> {
        self.0.cycle(async |_| (), true).await;

        match self.0.failure.take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    pub fn attach<D: Driver>(
        &self,
        transport: &Transport<D>,
    ) -> Result<ProviderChannel<GameServer, D>, ListenError> {
        let mut provider = Provider::new(transport, ChannelOptions::default());
        let connection = self.0.index.borrow_mut().create_connection_id();
        let spawn = connection::create_spawner(transport);

        provider.subscribe_close({
            let (state, spawn) = (Rc::downgrade(&self.0), Rc::clone(&spawn));

            move |_| {
                if let Some(state) = state.upgrade() {
                    state.end_connection(connection, &spawn);
                }
            }
        });
        connection::attach(&self.0, connection, &mut provider, &spawn);

        let channel = provider.listen()?;

        self.0
            .index
            .borrow_mut()
            .add_connection(connection, Rc::new(channel.clone()));
        self.0.start_ticks(&spawn);

        Ok(channel)
    }

    pub async fn object_count(&self) -> usize {
        let state = self.0.world.lock().await;

        state.trees.object_count()
    }

    /// Writes outside a cycle enter the transaction the next cycle rolls back; use change_world for changes.
    pub async fn world(&self) -> WorldView<'_> {
        WorldView(self.0.world.lock().await)
    }

    pub async fn world_clone(&self) -> World {
        self.0.world.lock().await.world.as_ref().clone()
    }

    pub async fn read_world<T>(&self, read: impl AsyncFnOnce(&World) -> T) -> T {
        self.0
            .cycle(
                async |state| {
                    state
                        .world
                        .handle
                        .read_route(async || read(&state.world).await)
                        .await
                },
                false,
            )
            .await
    }

    pub async fn change_world<T>(&self, change: impl AsyncFnOnce(&World) -> T) -> T {
        self.0
            .cycle(async |state| change(&state.world).await, true)
            .await
    }
}

impl ServerState {}

pub(crate) type ConnectionChannel = Rc<dyn GameServerChannel>;
