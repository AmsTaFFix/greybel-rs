mod lifecycle;

use std::rc::{Rc, Weak};

use duplex_channel::{Dispatch, Exchange, NextMessage, NextNotification};
use duplex_core::{Message, NotificationMessage};
use duplex_provider::Provider;
use duplex_scheduler::{LocalTask, Scheduler};
use duplex_transport::{Driver, Transport};
use greyhack_world::World;
use greyhack_world_core::WorldError;
use greyhack_world_programs::protocol::{
    GameServer, ProgramId, ProgramThrottle, ReleaseObjects, ScriptFailure,
};
use greyhack_world_router::{
    Call, CycleAccess, Operation, OperationResponse, ResponderOf, RouteCall, RouteContext,
    RouteKind,
};
use typecast_binary::Binary;

use crate::server::ServerState;
use crate::{OperationError, Result};

pub(crate) struct Connection {
    state: Weak<ServerState>,
    pub(crate) id: u32,
    spawn: Spawner,
}

pub(crate) type Spawner = Rc<dyn Fn(LocalTask)>;

pub(crate) fn create_spawner<D: Driver>(transport: &Transport<D>) -> Spawner {
    let scheduler = transport.driver().scheduler().clone();

    Rc::new(move |task| scheduler.spawn(task))
}

pub(crate) fn attach<D: Driver>(
    state: &Rc<ServerState>,
    id: u32,
    provider: &mut Provider<GameServer, D>,
    spawn: &Spawner,
) {
    let connection = Rc::new(Connection {
        state: Rc::downgrade(state),
        id,
        spawn: Rc::clone(spawn),
    });
    let release_connection = Rc::clone(&connection);

    provider.subscribe::<ReleaseObjects<'static>>(move |message, _next| {
        let (connection, objects) = (Rc::clone(&release_connection), message.objects.to_vec());

        (release_connection.spawn)(Box::pin(async move {
            if let Some(state) = connection.state() {
                state.release(connection.id, &objects);
            }
        }));
    });
    lifecycle::attach(&connection, provider);
    GameServer::attach_dispatch(provider, &connection);
}

impl Connection {
    pub(crate) fn state(&self) -> Option<Rc<ServerState>> {
        self.state.upgrade()
    }

    fn send_throttle(&self, state: &ServerState, program: Option<ProgramId>) {
        if let Some(program) = program
            && let Some(milliseconds) = state.take_throttle(self.id, program)
            && let Some(channel) = state.index.borrow().connection_channel(self.id)
        {
            let _ = channel.send_program_throttle(&ProgramThrottle {
                program,
                milliseconds,
            });
        }
    }

    pub(crate) fn operate<D, M, R>(
        self: &Rc<Self>,
        provider: &Provider<GameServer, D>,
        run: impl AsyncFn(&Rc<ServerState>, &Self, M) -> Result<R> + 'static,
    ) where
        D: Driver,
        M: Message<
                Sender = <GameServer as duplex_core::Peer>::Remote,
                Exchange = OperationResponse<R>,
            > + Operation
            + duplex_channel::InboundMessage<Binary>
            + 'static,
        R: 'static,
    {
        let connection = Rc::clone(self);
        let run = Rc::new(run);

        provider.handle(move |message: M, responder: ResponderOf<M>, _next| {
            let (connection, run) = (Rc::clone(&connection), Rc::clone(&run));
            let spawn = Rc::clone(&connection.spawn);

            spawn(Box::pin(async move {
                let Some(state) = connection.state() else {
                    return;
                };
                let program = message.program();
                let result = run(&state, &connection, message).await;

                if let Some(program) = program
                    && matches!(
                        result,
                        Err(OperationError::Script(ScriptFailure::ConnectionInterrupted))
                    )
                {
                    state
                        .cycle(
                            async |world_state| {
                                state
                                    .close_lost_terminal(
                                        world_state,
                                        connection.id,
                                        program,
                                        &result,
                                        false,
                                    )
                                    .await;
                            },
                            true,
                        )
                        .await;
                }

                respond_lifecycle::<M, R>(&state, &connection, program, responder, result);
            }));
        });
    }

    fn cycle_route(self: &Rc<Self>, route: Box<dyn RouteCall<World, WorldError>>, commit: bool) {
        let connection = Rc::clone(self);
        let spawn = Rc::clone(&connection.spawn);

        spawn(Box::pin(async move {
            let Some(state) = connection.state() else {
                return;
            };
            let program = route.program();
            let key = program.and_then(|program| state.trees.tree_by_program(program));

            state
                .respond(
                    connection.id,
                    program,
                    async |world_state| {
                        async {
                            let program = program
                                .ok_or(OperationError::Script(ScriptFailure::ProgramEnded))?;
                            let key =
                                key.ok_or(OperationError::Script(ScriptFailure::ProgramEnded))?;

                            if world_state
                                .tree(key)
                                .is_none_or(|tree| tree.active_program(program).is_none())
                            {
                                return Err(OperationError::Script(ScriptFailure::ProgramEnded));
                            }

                            world_state
                                .tree_mut(key)
                                .expect("the indexed tree exists")
                                .begin_route();

                            let call = Call { tree: key, program };
                            let context = RouteContext::new(
                                world_state.world.clone(),
                                world_state.trees.clone(),
                            )
                            .with_prints(state.prints.clone());
                            let result = if route.kind() == RouteKind::Read {
                                world_state
                                    .world
                                    .handle
                                    .read_route(async || route.run(&context, call).await)
                                    .await
                            } else {
                                route.run(&context, call).await
                            };
                            let terminal_reboot = world_state
                                .tree_mut(key)
                                .expect("the indexed tree exists")
                                .take_effects()
                                .has_terminal_reboot;

                            state
                                .close_lost_terminal(
                                    world_state,
                                    connection.id,
                                    program,
                                    &result,
                                    terminal_reboot,
                                )
                                .await;

                            result
                        }
                        .await
                    },
                    |result| respond(&state, &connection, program, &*route, result),
                    commit,
                )
                .await;
        }));
    }

    fn operate_route(self: &Rc<Self>, route: Box<dyn RouteCall<World, WorldError>>) {
        let connection = Rc::clone(self);
        let spawn = Rc::clone(&connection.spawn);

        spawn(Box::pin(async move {
            let Some(state) = connection.state() else {
                return;
            };
            let program = route.program();
            let result = async {
                let program = program.ok_or(OperationError::Script(ScriptFailure::ProgramEnded))?;
                let tree = state
                    .trees
                    .tree_by_program(program)
                    .ok_or(OperationError::Script(ScriptFailure::ProgramEnded))?;
                let (modules, trees) = {
                    let world = state.world.lock().await;

                    (world.world.clone(), world.trees.clone())
                };
                let context = RouteContext::with_cycles(
                    modules,
                    trees,
                    CycleAccess::new(connection.id, state.as_ref()),
                )
                .with_prints(state.prints.clone());

                route.run(&context, Call { tree, program }).await
            }
            .await;

            if let Some(program) = program
                && matches!(
                    result,
                    Err(OperationError::Script(ScriptFailure::ConnectionInterrupted))
                )
            {
                state
                    .cycle(
                        async |world_state| {
                            state
                                .close_lost_terminal(
                                    world_state,
                                    connection.id,
                                    program,
                                    &result,
                                    false,
                                )
                                .await;
                        },
                        true,
                    )
                    .await;
            }

            state.send_program_prints();
            respond(&state, &connection, program, &*route, result);
        }));
    }
}

impl Dispatch for Connection {
    fn dispatch_message<M: Message<Exchange: Exchange> + 'static>(
        self: Rc<Self>,
        message: M,
        responder: ResponderOf<M>,
        next: NextMessage<M>,
    ) {
        let Some(state) = self.state() else {
            return;
        };

        if !state.routes.contains::<M>() {
            next.call(message, responder);

            return;
        }

        let route = state
            .routes
            .call::<M, World, WorldError>(message, responder)
            .expect("the route table contains the message");
        let kind = route.kind();

        match kind {
            RouteKind::Read => self.cycle_route(route, false),
            RouteKind::Change => self.cycle_route(route, true),
            RouteKind::Wait => self.operate_route(route),
        }
    }

    fn dispatch_notification<N: NotificationMessage + 'static>(
        &self,
        message: N::Ref<'_>,
        next: NextNotification<N>,
    ) {
        next.call(message);
    }
}

fn respond_lifecycle<M, R>(
    state: &ServerState,
    connection: &Connection,
    program: Option<ProgramId>,
    responder: ResponderOf<M>,
    result: Result<R>,
) where
    M: Message<Exchange = OperationResponse<R>>,
    R: 'static,
{
    match result {
        Ok(value) => responder.respond(value),
        Err(OperationError::Script(failure)) => responder.fail(failure),
        Err(OperationError::World(WorldError::GameCrash)) => {
            responder.fail(ScriptFailure::GameCrash);
        }
        Err(OperationError::World(error)) => state.record_failure(error),
        Err(OperationError::UnknownObject) => {}
    }

    connection.send_throttle(state, program);
}

fn respond(
    state: &ServerState,
    connection: &Connection,
    program: Option<ProgramId>,
    route: &dyn RouteCall<World, WorldError>,
    result: Result<Box<dyn std::any::Any>>,
) {
    match result {
        Ok(value) => route.respond(Ok(value)),
        Err(OperationError::Script(failure)) => route.respond(Err(failure)),
        Err(OperationError::World(WorldError::GameCrash)) => {
            route.respond(Err(ScriptFailure::GameCrash));
        }
        Err(OperationError::World(error)) => state.record_failure(error),
        Err(OperationError::UnknownObject) => {}
    }

    connection.send_throttle(state, program);
}
