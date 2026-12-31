use std::collections::VecDeque;
use std::sync::Mutex;

pub use crate::protocol::bridge::{LoadStage, LogLevel, MessageLevel};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadFailure {
    pub code: i32,
    pub description: String,
    pub domain: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A call of a bootstrap's `send`; `is_trusted` if during the bridge's input.
    Command {
        view: u32,
        name: String,
        argument: String,
        is_trusted: bool,
    },
    Console {
        view: u32,
        level: MessageLevel,
        message: String,
        source: String,
        line: u32,
        column: u32,
    },
    Cursor {
        view: u32,
        cursor: i32,
    },
    Load {
        view: u32,
        stage: LoadStage,
        url: String,
        failure: Option<LoadFailure>,
    },
    Log {
        level: LogLevel,
        message: String,
    },
    /// A page's clipboard write during an authorized Copy or Cut operation.
    Clipboard {
        view: u32,
        operation: u64,
        text: String,
    },
    /// The renderer exited while active, with its views.
    Exit {
        code: Option<i32>,
    },
}

/// Events from the connection thread for the game's main thread. A full queue drops the oldest event.
pub struct EventQueue {
    events: Mutex<VecDeque<Event>>,
}

impl EventQueue {
    const CAPACITY: usize = 4096;

    pub const fn new() -> Self {
        Self {
            events: Mutex::new(VecDeque::new()),
        }
    }

    pub fn push(&self, event: Event) {
        let mut events = self
            .events
            .lock()
            .unwrap_or_else(|error| error.into_inner());

        if events.len() == Self::CAPACITY {
            events.pop_front();
        }

        events.push_back(event);
    }

    pub fn log(&self, level: LogLevel, message: impl Into<String>) {
        self.push(Event::Log {
            level,
            message: message.into(),
        });
    }

    pub fn pop(&self) -> Option<Event> {
        self.events
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .pop_front()
    }

    pub fn clear(&self) {
        self.events
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clear();
    }
}

impl Default for EventQueue {
    fn default() -> Self {
        Self::new()
    }
}

pub static EVENTS: EventQueue = EventQueue::new();
