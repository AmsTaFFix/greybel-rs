use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use duplex_channel::{Exchange, ResponderOf};
use duplex_core::Message;
use greyhack_world_programs::RouteResult;
use greyhack_world_programs::protocol::{GameServer, ProgramId, ScriptFailure};

use crate::operation::Operation;
use crate::{Call, OperationResponse, RouteContext, WorldContext};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteKind {
    Read,
    Change,
    Wait,
}

pub type RouteFuture<'a, T, E> = Pin<Box<dyn Future<Output = RouteResult<T, E>> + 'a>>;

trait TypedHandler<M, R, W: WorldContext, E> {
    fn call<'a>(
        &'a self,
        context: &'a RouteContext<'a, W>,
        call: Call,
        message: M,
    ) -> RouteFuture<'a, R, E>;
}

struct HandlerFn<F>(F);

impl<M, R, W, E, F> TypedHandler<M, R, W, E> for HandlerFn<F>
where
    M: Message + 'static,
    W: WorldContext,
    F: AsyncFn(&RouteContext<'_, W>, Call, M) -> RouteResult<R, E>,
{
    fn call<'a>(
        &'a self,
        context: &'a RouteContext<'a, W>,
        call: Call,
        message: M,
    ) -> RouteFuture<'a, R, E> {
        Box::pin((self.0)(context, call, message))
    }
}

pub struct Route<M: Message<Exchange: Exchange>, R, W: WorldContext, E> {
    kind: RouteKind,
    handler: Rc<dyn TypedHandler<M, R, W, E>>,
    respond: fn(ResponderOf<M>, R),
    fail: fn(ResponderOf<M>, ScriptFailure),
    program: fn(&M) -> Option<ProgramId>,
}

impl<M: Message<Exchange: Exchange>, R, W: WorldContext, E> Route<M, R, W, E> {
    #[must_use]
    pub const fn kind(&self) -> RouteKind {
        self.kind
    }

    pub fn respond(&self, responder: ResponderOf<M>, value: R) {
        (self.respond)(responder, value);
    }

    pub fn fail(&self, responder: ResponderOf<M>, failure: ScriptFailure) {
        (self.fail)(responder, failure);
    }

    pub fn program(&self, message: &M) -> Option<ProgramId> {
        (self.program)(message)
    }

    pub async fn run(
        &self,
        context: &RouteContext<'_, W>,
        call: Call,
        message: M,
    ) -> RouteResult<R, E> {
        self.handler.call(context, call, message).await
    }
}

#[doc(hidden)]
pub trait RouteCall<W: WorldContext, E> {
    fn kind(&self) -> RouteKind;
    fn program(&self) -> Option<ProgramId>;
    fn run<'a>(
        &'a self,
        context: &'a RouteContext<'a, W>,
        call: Call,
    ) -> RouteFuture<'a, Box<dyn Any>, E>;

    fn respond(&self, result: Result<Box<dyn Any>, ScriptFailure>);
}

#[doc(hidden)]
trait ErasedRouteFactory<W: WorldContext, E>: Any {
    fn call(&self, message: Box<dyn Any>, responder: Box<dyn Any>) -> Box<dyn RouteCall<W, E>>;
}

struct CallPackage<M: Message<Exchange: Exchange>, R, W: WorldContext, E> {
    route: Rc<Route<M, R, W, E>>,
    message: RefCell<Option<M>>,
    responder: RefCell<Option<ResponderOf<M>>>,
}

impl<M, R, W, E> RouteCall<W, E> for CallPackage<M, R, W, E>
where
    M: Message<Exchange: Exchange> + 'static,
    R: 'static,
    W: WorldContext + 'static,
    E: 'static,
{
    fn kind(&self) -> RouteKind {
        self.route.kind
    }

    fn program(&self) -> Option<ProgramId> {
        (self.route.program)(self.message.borrow().as_ref().expect("call has a message"))
    }

    fn run<'a>(
        &'a self,
        context: &'a RouteContext<'a, W>,
        call: Call,
    ) -> RouteFuture<'a, Box<dyn Any>, E> {
        let message = self.message.borrow_mut().take().expect("a route runs once");

        Box::pin(async move {
            self.route
                .run(context, call, message)
                .await
                .map(|value| Box::new(value) as Box<dyn Any>)
        })
    }

    fn respond(&self, result: Result<Box<dyn Any>, ScriptFailure>) {
        let responder = self
            .responder
            .borrow_mut()
            .take()
            .expect("a route responds once");

        match result {
            Ok(value) => self.route.respond(
                responder,
                *value
                    .downcast::<R>()
                    .expect("route response has its declared type"),
            ),
            Err(failure) => self.route.fail(responder, failure),
        }
    }
}

impl<M, R, W, E> ErasedRouteFactory<W, E> for Route<M, R, W, E>
where
    M: Message<Exchange: Exchange> + Operation + 'static,
    R: 'static,
    W: WorldContext + 'static,
    E: 'static,
{
    fn call(&self, message: Box<dyn Any>, responder: Box<dyn Any>) -> Box<dyn RouteCall<W, E>> {
        Box::new(CallPackage {
            route: Rc::new(Route {
                kind: self.kind,
                handler: self.handler.clone(),
                respond: self.respond,
                fail: self.fail,
                program: self.program,
            }),
            message: RefCell::new(Some(
                *message.downcast::<M>().expect("message matches its route"),
            )),
            responder: RefCell::new(Some(
                *responder
                    .downcast::<ResponderOf<M>>()
                    .expect("responder matches its message"),
            )),
        })
    }
}

pub struct RouteTable {
    handlers: RefCell<HashMap<TypeId, Rc<dyn Any>>>,
}

impl Default for RouteTable {
    fn default() -> Self {
        Self {
            handlers: RefCell::new(HashMap::new()),
        }
    }
}

impl RouteTable {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn read<M, R, W, E>(
        &self,
        handler: impl AsyncFn(&RouteContext<'_, W>, Call, M) -> RouteResult<R, E> + 'static,
    ) where
        M: Message<
                Sender = <GameServer as duplex_core::Peer>::Remote,
                Exchange = OperationResponse<R>,
            > + Operation
            + 'static,
        R: 'static,
        W: WorldContext + 'static,
        E: 'static,
    {
        self.insert(RouteKind::Read, handler);
    }

    pub fn change<M, R, W, E>(
        &self,
        handler: impl AsyncFn(&RouteContext<'_, W>, Call, M) -> RouteResult<R, E> + 'static,
    ) where
        M: Message<
                Sender = <GameServer as duplex_core::Peer>::Remote,
                Exchange = OperationResponse<R>,
            > + Operation
            + 'static,
        R: 'static,
        W: WorldContext + 'static,
        E: 'static,
    {
        self.insert(RouteKind::Change, handler);
    }

    pub fn wait<M, R, W, E>(
        &self,
        handler: impl AsyncFn(&RouteContext<'_, W>, Call, M) -> RouteResult<R, E> + 'static,
    ) where
        M: Message<
                Sender = <GameServer as duplex_core::Peer>::Remote,
                Exchange = OperationResponse<R>,
            > + Operation
            + 'static,
        R: 'static,
        W: WorldContext + 'static,
        E: 'static,
    {
        self.insert(RouteKind::Wait, handler);
    }

    #[must_use]
    pub fn call<M, W, E>(
        &self,
        message: M,
        responder: ResponderOf<M>,
    ) -> Option<Box<dyn RouteCall<W, E>>>
    where
        M: Message<Exchange: Exchange> + 'static,
        W: WorldContext + 'static,
        E: 'static,
    {
        let factory = self
            .handlers
            .borrow()
            .get(&TypeId::of::<M>())?
            .clone()
            .downcast::<Rc<dyn ErasedRouteFactory<W, E>>>()
            .ok()?;

        Some(factory.call(Box::new(message), Box::new(responder)))
    }

    #[must_use]
    pub fn remove<M: 'static>(&self) -> bool {
        self.handlers
            .borrow_mut()
            .remove(&TypeId::of::<M>())
            .is_some()
    }

    #[must_use]
    pub fn contains<M: 'static>(&self) -> bool {
        self.handlers.borrow().contains_key(&TypeId::of::<M>())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.handlers.borrow().len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.handlers.borrow().is_empty()
    }

    fn insert<M, R, W, E>(
        &self,
        kind: RouteKind,
        handler: impl AsyncFn(&RouteContext<'_, W>, Call, M) -> RouteResult<R, E> + 'static,
    ) where
        M: Message<
                Sender = <GameServer as duplex_core::Peer>::Remote,
                Exchange = OperationResponse<R>,
            > + Operation
            + 'static,
        R: 'static,
        W: WorldContext + 'static,
        E: 'static,
    {
        let handler: Rc<dyn TypedHandler<M, R, W, E>> = Rc::new(HandlerFn(handler));
        let route = Rc::new(Route {
            kind,
            handler,
            respond: |responder, value| responder.respond(value),
            fail: |responder, failure| responder.fail(failure),
            program: |message| message.program(),
        });
        let factory: Rc<dyn ErasedRouteFactory<W, E>> = route;
        let previous = self
            .handlers
            .borrow_mut()
            .insert(TypeId::of::<M>(), Rc::new(factory));

        assert!(previous.is_none(), "a message has two domain routes");
    }
}
