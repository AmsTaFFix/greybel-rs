#![deny(clippy::await_holding_refcell_ref)]

mod events;
mod routines;
mod work;

pub use events::{Event, EventError, EventFuture, EventQueue};
pub use routines::{
    BoxFuture, Entry, QUEUE_TABLES, Result, Routine, RoutineError, RoutineId, Scheduler, Window,
};
pub use work::{
    Work, WorkCancelFuture, WorkCancellation, WorkCompletion, WorkEnvelope, WorkId, WorkOwner,
    WorkQueue,
};
