use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;
use std::rc::Rc;

use crate::{Event, EventError, EventQueue};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkId(u64);

impl WorkId {
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl From<crate::RoutineId> for WorkId {
    fn from(id: crate::RoutineId) -> Self {
        Self::new(id.value())
    }
}

pub struct Work<T> {
    id: WorkId,
    result: PhantomData<fn() -> T>,
}

impl<T> Copy for Work<T> {}
impl<T> Clone for Work<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Work<T> {
    #[must_use]
    pub const fn id(&self) -> WorkId {
        self.id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("work was cancelled")]
pub struct WorkCancellation;

pub type WorkCancelFuture<'a> = Pin<Box<dyn Future<Output = Result<bool, EventError>> + 'a>>;

pub trait WorkOwner {
    fn cancel(&self, id: WorkId) -> WorkCancelFuture<'_>;

    fn clear_tree(&self, _id: WorkId, _state: &mut greyhack_world_programs::StateMap) {}
}

pub struct WorkEnvelope {
    pub id: WorkId,
    result: Result<Box<dyn Any>, WorkCancellation>,
}

impl std::fmt::Debug for WorkEnvelope {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WorkEnvelope")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl WorkEnvelope {
    pub fn into_result(self) -> Result<Box<dyn Any>, WorkCancellation> {
        self.result
    }

    pub fn take<T: 'static>(self) -> Result<T, WorkCancellation> {
        match self.result {
            Ok(result) => Ok(*result
                .downcast::<T>()
                .expect("work result matches the type requested by its waiter")),
            Err(error) => Err(error),
        }
    }
}

pub struct WorkCompletion {
    pub id: WorkId,
    result: RefCell<Option<WorkOutcome>>,
}

impl WorkCompletion {
    pub fn take_envelope(&self) -> Option<WorkEnvelope> {
        let result = match self.result.borrow_mut().take()? {
            WorkOutcome::Completion(result) => Ok(result),
            WorkOutcome::Cancellation => Err(WorkCancellation),
        };

        Some(WorkEnvelope {
            id: self.id,
            result,
        })
    }

    pub fn take<T: 'static>(&self) -> Option<Result<T, WorkCancellation>> {
        self.take_envelope().map(WorkEnvelope::take)
    }
}

impl Event for WorkCompletion {}

enum WorkOutcome {
    Completion(Box<dyn Any>),
    Cancellation,
}

#[derive(Debug)]
pub struct WorkQueue {
    next_id: Cell<u64>,
    events: Rc<EventQueue>,
    computers: RefCell<HashMap<u32, Vec<WorkId>>>,
}

impl WorkQueue {
    pub fn new(events: Rc<EventQueue>) -> Self {
        Self {
            next_id: Cell::new(0),
            events,
            computers: RefCell::new(HashMap::new()),
        }
    }

    pub fn start<T: 'static>(&self) -> Work<T> {
        let id = self.next_id.get();

        self.next_id
            .set(id.checked_add(1).expect("work IDs fit u64"));

        Work {
            id: WorkId::new(id),
            result: PhantomData,
        }
    }

    pub fn link_computer(&self, work: WorkId, computer: u32) {
        self.computers
            .borrow_mut()
            .entry(computer)
            .or_default()
            .push(work);
    }

    pub fn cancel_computers(&self, computers: &[u32]) {
        for computer in computers {
            let work_ids = self
                .computers
                .borrow_mut()
                .remove(computer)
                .unwrap_or_default();

            for id in work_ids {
                self.cancel(id);
            }
        }
    }

    pub fn finish<T: 'static>(&self, work: WorkId, result: T) {
        self.unlink(work);
        self.events.publish(WorkCompletion {
            id: work,
            result: RefCell::new(Some(WorkOutcome::Completion(Box::new(result)))),
        });
    }

    pub fn cancel(&self, work: WorkId) {
        self.unlink(work);
        self.events.publish(WorkCompletion {
            id: work,
            result: RefCell::new(Some(WorkOutcome::Cancellation)),
        });
    }

    fn unlink(&self, work: WorkId) {
        self.computers.borrow_mut().retain(|_, ids| {
            ids.retain(|id| *id != work);

            !ids.is_empty()
        });
    }
}
