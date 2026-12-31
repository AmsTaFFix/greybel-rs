use greyhack_world_storage::TableSet;

pub(super) const PASSWORD: TableSet = TableSet::new(
    "
-- the game's `Passwords` table; rows are never deleted
CREATE TABLE IF NOT EXISTS passwords (
    hash  TEXT PRIMARY KEY,
    plain TEXT NOT NULL
);
",
    &["passwords"],
);

pub(super) const PERSON: TableSet = TableSet::new(
    "
-- the game's `Persona`
CREATE TABLE IF NOT EXISTS persons (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT NOT NULL,
    surname      TEXT NOT NULL,
    gender       INTEGER NOT NULL
);

",
    &["persons"],
);
