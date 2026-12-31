use std::any::Any;
use std::rc::Rc;

use greyhack_world_effects::{Entry, RoutineId};
use greyhack_world_npcs::NpcEvent;

#[derive(Clone)]
pub struct ScheduledRoutine {
    pub id: RoutineId,
    pub at: u64,
    pub key: &'static str,
    data: Rc<dyn Any>,
}

impl ScheduledRoutine {
    pub fn from_entry(entry: Entry) -> Self {
        Self {
            id: entry.id,
            at: entry.due_time,
            key: entry.key,
            data: Rc::from(entry.into_any()),
        }
    }

    pub fn data<T: Any>(&self) -> Option<&T> {
        self.data.downcast_ref()
    }
}

impl PartialEq for ScheduledRoutine {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.at == other.at && self.key == other.key
    }
}

impl Eq for ScheduledRoutine {}

impl std::fmt::Debug for ScheduledRoutine {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ScheduledRoutine")
            .field("id", &self.id)
            .field("at", &self.at)
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

pub trait RoutineReport: Any + std::fmt::Debug {
    fn as_any(&self) -> &dyn Any;
}

impl<T: Any + std::fmt::Debug> RoutineReport for T {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug)]
pub struct TickReport {
    pub at: u64,
    pub date: String,
    pub routines: Vec<&'static str>,
    pub npc_events: Vec<NpcEvent>,
    pub errors: Vec<Box<dyn RoutineReport>>,
}
