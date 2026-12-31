use std::any::Any;
use std::fmt::{Debug, Display};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

use greyhack_world_storage::TableSet;
use turso::Connection;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RoutineId(u64);

impl RoutineId {
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

pub struct RoutineError(Box<dyn std::error::Error>);

impl RoutineError {
    pub fn new(error: impl std::error::Error + 'static) -> Self {
        Self(Box::new(error))
    }
}

impl Display for RoutineError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.0, formatter)
    }
}

impl std::error::Error for RoutineError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.0.as_ref())
    }
}

impl From<turso::Error> for RoutineError {
    fn from(error: turso::Error) -> Self {
        Self::new(error)
    }
}

pub type Result<T> = std::result::Result<T, RoutineError>;

pub trait Routine: 'static {
    type Data: Any;

    const KEY: &'static str;
    const PRIORITY: i64;

    fn tables() -> TableSet;

    fn store(
        &self,
        conn: &Connection,
        id: RoutineId,
        data: &Self::Data,
    ) -> impl Future<Output = Result<()>>;

    fn load(
        &self,
        conn: &Connection,
        id: RoutineId,
    ) -> impl Future<Output = Result<Option<Self::Data>>>;

    fn run(&self, id: RoutineId, data: Self::Data) -> impl Future<Output = Result<()>>;

    fn handle_removal(&self, _id: RoutineId) -> impl Future<Output = Result<()>> {
        async { Ok(()) }
    }

    fn cancel_for_computers(
        &self,
        _conn: &Connection,
        _computers: &[u32],
    ) -> impl Future<Output = Result<()>> {
        async { Ok(()) }
    }
}

pub(crate) trait DynRoutine {
    fn key(&self) -> &'static str;
    fn priority(&self) -> i64;
    fn tables(&self) -> TableSet;
    fn store<'a>(
        &'a self,
        conn: &'a Connection,
        id: RoutineId,
        data: &'a dyn Any,
    ) -> BoxFuture<'a, Result<()>>;

    fn load<'a>(
        &'a self,
        conn: &'a Connection,
        id: RoutineId,
    ) -> BoxFuture<'a, Result<Option<Box<dyn Any>>>>;

    fn run<'a>(&'a self, id: RoutineId, data: Box<dyn Any>) -> BoxFuture<'a, Result<()>>;
    fn handle_removal<'a>(&'a self, id: RoutineId) -> BoxFuture<'a, Result<()>>;
    fn cancel_for_computers<'a>(
        &'a self,
        conn: &'a Connection,
        computers: &'a [u32],
    ) -> BoxFuture<'a, Result<()>>;
}

pub(crate) struct Adapter<R>(pub(crate) Rc<R>);

impl<R: Routine> DynRoutine for Adapter<R> {
    fn key(&self) -> &'static str {
        R::KEY
    }

    fn priority(&self) -> i64 {
        R::PRIORITY
    }

    fn tables(&self) -> TableSet {
        R::tables()
    }

    fn store<'a>(
        &'a self,
        conn: &'a Connection,
        id: RoutineId,
        data: &'a dyn Any,
    ) -> BoxFuture<'a, Result<()>> {
        let data = data
            .downcast_ref::<R::Data>()
            .expect("a scheduled routine has the data of its kind");

        Box::pin(self.0.store(conn, id, data))
    }

    fn load<'a>(
        &'a self,
        conn: &'a Connection,
        id: RoutineId,
    ) -> BoxFuture<'a, Result<Option<Box<dyn Any>>>> {
        Box::pin(async move {
            Ok(self
                .0
                .load(conn, id)
                .await?
                .map(|data| Box::new(data) as Box<dyn Any>))
        })
    }

    fn run<'a>(&'a self, id: RoutineId, data: Box<dyn Any>) -> BoxFuture<'a, Result<()>> {
        let data = *data
            .downcast::<R::Data>()
            .expect("a queue row has the data of its kind");

        Box::pin(self.0.run(id, data))
    }

    fn handle_removal<'a>(&'a self, id: RoutineId) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.0.handle_removal(id))
    }

    fn cancel_for_computers<'a>(
        &'a self,
        conn: &'a Connection,
        computers: &'a [u32],
    ) -> BoxFuture<'a, Result<()>> {
        Box::pin(self.0.cancel_for_computers(conn, computers))
    }
}

impl Debug for RoutineError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&self.0, formatter)
    }
}
