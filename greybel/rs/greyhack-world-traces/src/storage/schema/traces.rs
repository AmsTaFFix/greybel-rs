use greyhack_world_storage::TableSet;

pub(crate) const GROUP: TableSet = TableSet::new(
    "CREATE TABLE IF NOT EXISTS active_traces (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    admin_id    INTEGER NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    terminal    INTEGER NOT NULL,
    ends_at     INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS passive_traces (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    computer_id INTEGER NOT NULL UNIQUE REFERENCES computers(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS trace_state (
    id               INTEGER PRIMARY KEY CHECK (id = 0),
    strikes          INTEGER NOT NULL DEFAULT 0,
    token_generation INTEGER NOT NULL DEFAULT 0,
    passive_running  INTEGER NOT NULL DEFAULT 0,
    stage            INTEGER NOT NULL DEFAULT 0,
    from_ip          TEXT NOT NULL DEFAULT '',
    to_ip            TEXT NOT NULL DEFAULT '',
    origin_id        INTEGER
);

",
    &["active_traces", "passive_traces", "trace_state"],
);

pub const ACTIVE_TRACES: TableSet = TableSet::new(
    "CREATE TABLE IF NOT EXISTS routine_active_traces (
    routine_id INTEGER PRIMARY KEY REFERENCES routines(id) ON DELETE CASCADE,
    trace_id   INTEGER NOT NULL UNIQUE REFERENCES active_traces(id) ON DELETE CASCADE
);

",
    &["routine_active_traces"],
);

pub const PASSIVE_TRACES: TableSet = TableSet::new(
    "CREATE TABLE IF NOT EXISTS routine_passive_traces (
    routine_id INTEGER PRIMARY KEY REFERENCES routines(id) ON DELETE CASCADE
);

",
    &["routine_passive_traces"],
);
