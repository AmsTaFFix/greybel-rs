use greyhack_world_storage::TableSet;

pub(super) const TABLES: TableSet = TableSet::new(
    "CREATE TABLE IF NOT EXISTS networks (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    kind          INTEGER NOT NULL,
    public_ip     TEXT NOT NULL UNIQUE,
    domain        TEXT NOT NULL COLLATE NOCASE,
    contact_name  TEXT,
    contact_mail  TEXT,
    contact_phone TEXT,
    map_x         REAL NOT NULL,
    map_y         REAL NOT NULL,
    -- the administrator restores the LAN to this generated plan
    has_plan      INTEGER NOT NULL DEFAULT 0,
    -- disabled for nonpayment (`NetworkLan.disabledNetwork`)
    disabled      INTEGER NOT NULL DEFAULT 0,
    -- `RouterConfigOS.isHomeNetwork`
    home          INTEGER NOT NULL DEFAULT 0,
    -- index of an ISP speed pack (`NetworkLan.netSpeed`)
    net_speed     INTEGER NOT NULL DEFAULT 6,
    -- address named in NPC starter mission mail (`NetworkLan.missionCreated`; `Persona.GenerateMailStarterMission`)
    mission_contact TEXT
);
CREATE UNIQUE INDEX IF NOT EXISTS networks_domain ON networks (domain) WHERE domain <> '';
CREATE INDEX IF NOT EXISTS networks_map ON networks (map_x, map_y);

",
    &["networks"],
);
