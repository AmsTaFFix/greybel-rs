#![deny(clippy::await_holding_refcell_ref)]
// The world is not `Send`, so extension trait futures need no `Send` bound.
#![allow(async_fn_in_trait)]

pub(crate) mod generation;
pub mod modules;
pub mod routes;
pub(crate) mod routines;
pub(crate) mod storage;
mod world;

pub use generation::{PlayerOptions, WorldOptions};
pub use modules::{ModuleSet, WorldAssembly, assemble};
pub use routines::{RoutineReport, RoutineService, ScheduledRoutine, TickReport};
pub use storage::{WorldDatabase, build_world_schema};
pub use world::World;
