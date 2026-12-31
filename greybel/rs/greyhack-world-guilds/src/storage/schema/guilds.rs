use greyhack_world_storage::TableSet;

pub(crate) const GROUP: TableSet = TableSet::new(
    "CREATE TABLE IF NOT EXISTS guilds (
    id                     INTEGER PRIMARY KEY AUTOINCREMENT,
    name                   TEXT NOT NULL UNIQUE,
    bank_account           TEXT NOT NULL,
    total_exp              INTEGER NOT NULL DEFAULT 0,
    investment_perks       INTEGER NOT NULL DEFAULT 0,
    admin_restore_perks    INTEGER NOT NULL DEFAULT 0,
    has_crown              INTEGER NOT NULL DEFAULT 0,
    crown_shield_public_ip TEXT NOT NULL DEFAULT '',
    player_member          INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS guild_player_owners (
    guild_id INTEGER PRIMARY KEY REFERENCES guilds(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS guild_companies (
    guild_id   INTEGER NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    network_id INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    PRIMARY KEY (guild_id, network_id)
);

CREATE TABLE IF NOT EXISTS guild_admin_restore_disabled (
    guild_id   INTEGER NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    network_id INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    PRIMARY KEY (guild_id, network_id)
);

CREATE TABLE IF NOT EXISTS guild_admin_absences (
    guild_id     INTEGER NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    network_id   INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    percent      INTEGER NOT NULL,
    recovery_day INTEGER,
    recovering   INTEGER NOT NULL,
    PRIMARY KEY (guild_id, network_id)
);

CREATE TABLE IF NOT EXISTS company_shares (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    network_id   INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    bank_account TEXT NOT NULL,
    shares       INTEGER NOT NULL,
    UNIQUE (network_id, bank_account)
);

CREATE TABLE IF NOT EXISTS company_market (
    network_id INTEGER PRIMARY KEY REFERENCES networks(id) ON DELETE CASCADE,
    seed       INTEGER,
    ddos_until INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS crown_shield_networks (
    public_ip  TEXT PRIMARY KEY,
    guild_name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS crown_state (
    id        INTEGER PRIMARY KEY CHECK (id = 0),
    candidate TEXT NOT NULL,
    since     INTEGER NOT NULL
);

",
    &[
        "guilds",
        "guild_player_owners",
        "guild_companies",
        "guild_admin_restore_disabled",
        "guild_admin_absences",
        "company_shares",
        "company_market",
        "crown_shield_networks",
        "crown_state",
    ],
);
