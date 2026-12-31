use greyhack_world_storage::TableSet;

pub(super) const TABLES: TableSet = TableSet::new(
    "-- one identity per kind and version (`VersionsControl`), shared by files, ports, routers
CREATE TABLE IF NOT EXISTS libraries (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    kind    INTEGER NOT NULL,
    version TEXT NOT NULL,
    UNIQUE (kind, version)
);

-- newest version per kind (`VersionsControl.lastLibs`), installed by repositories
CREATE TABLE IF NOT EXISTS library_latest (
    kind       INTEGER PRIMARY KEY,
    library_id INTEGER NOT NULL REFERENCES libraries(id)
);

",
    &["libraries", "library_latest"],
);
