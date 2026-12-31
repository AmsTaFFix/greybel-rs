use greyhack_world_storage::TableSet;

pub(crate) const GROUP: TableSet = TableSet::new(
    "CREATE TABLE IF NOT EXISTS sniffer_subscribers (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    router_id   INTEGER REFERENCES routers(computer_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS sniffer_subscribers_router ON sniffer_subscribers (router_id, id);

CREATE TABLE IF NOT EXISTS flood_subscribers (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    origin      TEXT NOT NULL,
    counted     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS flood_subscribers_computer ON flood_subscribers (computer_id, origin);
",
    &["sniffer_subscribers", "flood_subscribers"],
);

pub(crate) const VOLATILE: TableSet = TableSet::volatile(
    "DELETE FROM sniffer_subscribers;
DELETE FROM flood_subscribers;
",
);
