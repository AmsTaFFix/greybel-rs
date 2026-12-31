mod types;

pub use types::{
    Breakpoint, DebugEntry, DebugFrame, DebugValue, LineProfileEntry, ProfileEntry, StackItem,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepMode {
    Into = 0,
    Over = 1,
    Out = 2,
}
