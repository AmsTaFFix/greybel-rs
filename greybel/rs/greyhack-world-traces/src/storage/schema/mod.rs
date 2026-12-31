mod traces;

pub(crate) use traces::GROUP;
pub use traces::{ACTIVE_TRACES, PASSIVE_TRACES};

pub(crate) const VOLATILE: greyhack_world_storage::TableSet =
    greyhack_world_storage::TableSet::volatile("DELETE FROM active_traces;\n");
