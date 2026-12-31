use greyhack_world_storage::TableSet;

pub(super) const TABLES: TableSet = TableSet::new(
    "-- the game's LAN tree (`NetworkLan`); the main router has no parent
CREATE TABLE IF NOT EXISTS computers (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    kind        INTEGER NOT NULL,
    network_id  INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    parent_id   INTEGER REFERENCES computers(id) ON DELETE CASCADE,
    parent_seq  INTEGER,
    router_id   INTEGER REFERENCES computers(id) ON DELETE SET NULL,
    gateway     TEXT NOT NULL DEFAULT '',
    name        TEXT NOT NULL,
    -- empty for a hub, which has no address
    local_ip    TEXT NOT NULL,
    next_pid    INTEGER NOT NULL,
    reboot_end  INTEGER NOT NULL DEFAULT 0,
    -- permanently unreachable (`LanPcInfo.isHidden`)
    hidden      INTEGER NOT NULL DEFAULT 0,
    -- NPC smartphone owner; unreachable while the NPC isn't at work (`LanPcInfo.npcOwner`)
    npc_owner   INTEGER REFERENCES persons(id) ON DELETE SET NULL,
    -- original network kind, retained across networks (`Computer.tipoRed`)
    network_kind INTEGER NOT NULL,
    -- player home network used for Ethernet (`PlayerConfigOS.rentalHomeIP`)
    rental_home_ip TEXT NOT NULL DEFAULT '',
    UNIQUE (parent_id, parent_seq)
);
CREATE INDEX IF NOT EXISTS computers_network ON computers (network_id, local_ip);
CREATE INDEX IF NOT EXISTS computers_local_ip ON computers (local_ip);
CREATE INDEX IF NOT EXISTS computers_router ON computers (router_id);

-- a LAN router without Wi-Fi has no ESSID or BSSID
CREATE TABLE IF NOT EXISTS routers (
    computer_id        INTEGER PRIMARY KEY REFERENCES computers(id) ON DELETE CASCADE,
    essid              TEXT,
    bssid              TEXT,
    wifi_password_hash TEXT NOT NULL REFERENCES passwords(hash),
    firewall_active    INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS routers_wifi ON routers (bssid COLLATE NOCASE, essid);

CREATE TABLE IF NOT EXISTS router_firewall_rules (
    id          INTEGER PRIMARY KEY,
    router_id   INTEGER NOT NULL REFERENCES routers(computer_id) ON DELETE CASCADE,
    allow       INTEGER NOT NULL,
    port        INTEGER,
    source      TEXT,
    destination TEXT
);
CREATE INDEX IF NOT EXISTS router_firewall_rules_router ON router_firewall_rules (router_id, id);


",
    &["computers", "routers", "router_firewall_rules"],
);
