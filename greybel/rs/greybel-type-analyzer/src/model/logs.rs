use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use rustc_hash::FxHashSet;

use super::{FunctionId, KeyRef, MapId, NameId, SemanticModel, Site, SlotId};

/// What the inference of a function read, other than its own code.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Dependency {
    SlotType(SlotId),
    /// All entries of a map.
    Entries(MapId),
    /// That the map has no such entry.
    AbsentEntry(MapId, Box<str>),
    /// The global variable of that name, or that there is none.
    Global(NameId),
    /// The side effects and the changes of the arguments of a function.
    Effects(Site),
    /// Whether the map has instances.
    Class(MapId),
    /// Whether the map was passed to an unknown function.
    OpaqueCall(MapId),
}

/// Notes which function reads what.
#[derive(Debug)]
pub(crate) struct ReadLog {
    reader: AtomicU32,
    /// The last reader of each slot, which usually reads it again.
    last_slot_readers: Vec<AtomicU32>,
    reads: Mutex<FxHashSet<(Dependency, FunctionId)>>,
}

impl ReadLog {
    const NO_READER: u32 = u32::MAX;

    pub(crate) fn new(slot_count: usize) -> Self {
        Self {
            reader: AtomicU32::new(Self::NO_READER),
            last_slot_readers: (0..slot_count)
                .map(|_| AtomicU32::new(Self::NO_READER))
                .collect(),
            reads: Mutex::default(),
        }
    }

    pub(crate) fn set_reader(&self, reader: Option<FunctionId>) {
        let reader = reader.map_or(Self::NO_READER, |reader| {
            u32::try_from(reader.index()).expect("fewer than 2^32 functions")
        });

        self.reader.store(reader, Ordering::Relaxed);
    }

    fn add(&self, dependency: impl FnOnce() -> Dependency) {
        let reader = self.reader.load(Ordering::Relaxed);

        if reader != Self::NO_READER {
            self.reads
                .lock()
                .expect("no reader panics")
                .insert((dependency(), FunctionId::from_u32(reader)));
        }
    }

    fn add_slot(&self, slot: SlotId) {
        let reader = self.reader.load(Ordering::Relaxed);

        if self
            .last_slot_readers
            .get(slot.index())
            .is_none_or(|last| last.swap(reader, Ordering::Relaxed) != reader)
        {
            self.add(|| Dependency::SlotType(slot));
        }
    }

    pub(crate) fn into_reads(self) -> FxHashSet<(Dependency, FunctionId)> {
        self.reads.into_inner().expect("no reader panics")
    }
}

/// The logs of one inference, which are no part of its result.
#[derive(Debug, Default)]
pub(super) struct Logs {
    reads: Option<Box<ReadLog>>,
    changes: Option<Vec<Dependency>>,
}

impl Clone for Logs {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for Logs {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Logs {}

impl SemanticModel {
    pub(crate) fn log_reads(&mut self) {
        self.logs.reads = Some(Box::new(ReadLog::new(self.slots.len())));
    }

    pub(crate) fn take_read_log(&mut self) -> Option<ReadLog> {
        self.logs.reads.take().map(|log| *log)
    }

    pub(crate) fn log_changes(&mut self) {
        self.logs.changes = Some(Vec::new());
    }

    pub(crate) fn take_changes(&mut self) -> Vec<Dependency> {
        self.logs
            .changes
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    pub(crate) fn change_count(&self) -> usize {
        self.logs.changes.as_ref().map_or(0, Vec::len)
    }

    pub(crate) fn set_reader(&self, reader: Option<FunctionId>) {
        if let Some(log) = &self.logs.reads {
            log.set_reader(reader);
        }
    }

    #[inline]
    pub(super) fn add_slot_read(&self, slot: SlotId) {
        if let Some(log) = &self.logs.reads {
            log.add_slot(slot);
        }
    }

    pub(crate) fn add_read(&self, dependency: impl FnOnce() -> Dependency) {
        if let Some(log) = &self.logs.reads {
            log.add(dependency);
        }
    }

    pub(super) fn add_absent_entry_read(&self, map: MapId, key: KeyRef<'_>) {
        self.add_read(|| Dependency::AbsentEntry(map, Dependency::key_name(key)));
    }

    pub(crate) fn add_change(&mut self, dependency: impl FnOnce() -> Dependency) {
        if let Some(changes) = &mut self.logs.changes {
            changes.push(dependency());
        }
    }

    pub(super) fn add_entry_change(&mut self, map: MapId, key: KeyRef<'_>) {
        self.add_change(|| Dependency::Entries(map));
        self.add_change(|| Dependency::AbsentEntry(map, Dependency::key_name(key)));
    }
}

impl Dependency {
    fn key_name(key: KeyRef<'_>) -> Box<str> {
        match key {
            KeyRef::String(name) => name.into(),
            KeyRef::Number(bits) => bits.to_string().into(),
        }
    }
}
