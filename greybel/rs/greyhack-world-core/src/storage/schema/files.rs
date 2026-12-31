use greyhack_world_storage::TableSet;

pub(super) const TABLES: TableSet = TableSet::new(
    "CREATE TABLE IF NOT EXISTS nodes (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    computer_id      INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    parent_id        INTEGER REFERENCES nodes(id) ON DELETE CASCADE,
    path             TEXT NOT NULL,
    -- a move appends
    seq              INTEGER NOT NULL,
    kind             INTEGER NOT NULL,
    owner            TEXT NOT NULL,
    grp              TEXT NOT NULL,
    permissions      TEXT NOT NULL,
    symlink          TEXT NOT NULL DEFAULT '',
    protected        INTEGER NOT NULL,
    timestamp        INTEGER NOT NULL DEFAULT 0,
    content          TEXT,
    size             INTEGER,
    allow_import     INTEGER,
    encrypt_password TEXT,
    -- source map JSON: sources and `[first, last, source, line]` mappings (`Archivo.helperImport`)
    source_map       TEXT,
    default_content  INTEGER NOT NULL DEFAULT 0,
    command_string   TEXT NOT NULL DEFAULT '',
    UNIQUE (computer_id, path)
);
CREATE UNIQUE INDEX IF NOT EXISTS nodes_root ON nodes (computer_id) WHERE parent_id IS NULL;
CREATE INDEX IF NOT EXISTS nodes_children ON nodes (parent_id, seq);

-- the application a file starts (`Archivo.comando`)
CREATE TABLE IF NOT EXISTS node_commands (
    node_id INTEGER PRIMARY KEY REFERENCES nodes(id) ON DELETE CASCADE,
    command INTEGER NOT NULL
);

-- many files share one library
CREATE TABLE IF NOT EXISTS node_libraries (
    node_id    INTEGER PRIMARY KEY REFERENCES nodes(id) ON DELETE CASCADE,
    library_id INTEGER NOT NULL REFERENCES libraries(id)
);
CREATE INDEX IF NOT EXISTS node_libraries_library ON node_libraries (library_id);

",
    &["nodes", "node_commands", "node_libraries"],
);
