use greyhack_world_storage::TableSet;

pub(super) const TABLES: TableSet = TableSet::new(
    "CREATE TABLE IF NOT EXISTS world_meta (
    id                     INTEGER PRIMARY KEY CHECK (id = 0),
    seed                   INTEGER NOT NULL,
    rng_state              INTEGER NOT NULL,
    -- 0 once a game over deleted the player's computer (`Database.GameOver`)
    player_computer_id     INTEGER NOT NULL,
    player_person_id       INTEGER NOT NULL REFERENCES persons(id),
    elapsed_seconds        INTEGER NOT NULL,
    clock_carry            INTEGER NOT NULL,
    -- keys licence plates and other derived values (`InfoGen.WorldSecret`)
    world_secret           BLOB NOT NULL
);
",
    &["world_meta"],
);
