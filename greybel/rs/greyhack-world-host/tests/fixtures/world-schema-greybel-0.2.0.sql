CREATE TABLE IF NOT EXISTS schema_versions (
    domain  TEXT PRIMARY KEY,
    version INTEGER NOT NULL
);


-- every hash the world ever set, as the game's `Passwords` table; never deleted
CREATE TABLE IF NOT EXISTS passwords (
    hash  TEXT PRIMARY KEY,
    plain TEXT NOT NULL
);

-- who a user account belongs to (`Persona`)
CREATE TABLE IF NOT EXISTS persons (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT NOT NULL,
    surname      TEXT NOT NULL,
    gender       INTEGER NOT NULL
);

-- one library per kind and version (`VersionsControl`), shared by every file, port and router of that version
CREATE TABLE IF NOT EXISTS libraries (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    kind    INTEGER NOT NULL,
    version TEXT NOT NULL,
    UNIQUE (kind, version)
);

-- the newest version of each library kind (`VersionsControl.lastLibs`), what repositories install
CREATE TABLE IF NOT EXISTS library_latest (
    kind       INTEGER PRIMARY KEY,
    library_id INTEGER NOT NULL REFERENCES libraries(id)
);

-- a network: what everything on it shares, the address it is reached at from outside and its owner
CREATE TABLE IF NOT EXISTS networks (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    kind          INTEGER NOT NULL,
    public_ip     TEXT NOT NULL UNIQUE,
    domain        TEXT NOT NULL COLLATE NOCASE,
    contact_name  TEXT,
    contact_mail  TEXT,
    contact_phone TEXT,
    map_x         REAL NOT NULL,
    map_y         REAL NOT NULL,
    -- whether its LAN was generated as the game generates one, which its administrator restores it to
    has_plan      INTEGER NOT NULL DEFAULT 0,
    -- disabled for not having been paid for (`NetworkLan.disabledNetwork`)
    disabled      INTEGER NOT NULL DEFAULT 0,
    -- the router's home-network marker (`RouterConfigOS.isHomeNetwork`)
    home          INTEGER NOT NULL DEFAULT 0,
    -- its connection speed, one of the ISP's packs (`NetworkLan.netSpeed`)
    net_speed     INTEGER NOT NULL DEFAULT 6,
    -- the address its NPCs' starter mission mail names, set when a mission was placed in it
    -- (`NetworkLan.missionCreated`; `Persona.GenerateMailStarterMission`)
    mission_contact TEXT
);
CREATE UNIQUE INDEX IF NOT EXISTS networks_domain ON networks (domain) WHERE domain <> '';
CREATE INDEX IF NOT EXISTS networks_map ON networks (map_x, map_y);

-- every device and computer of a network, as the game's LAN tree (`NetworkLan`): the main router has no parent, LAN
-- routers, switches, hubs and computers hang under a device in the order they were added. A computer's gateway is
-- its own (a hub's computers use the router that adopted them), and its router the one it is connected through.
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
    -- whether it can't be reached whatever the time (`LanPcInfo.isHidden`)
    hidden      INTEGER NOT NULL DEFAULT 0,
    -- the NPC whose smartphone it is (`LanPcInfo.npcOwner`), which can't be reached while the NPC isn't at work
    npc_owner   INTEGER REFERENCES persons(id) ON DELETE SET NULL,
    -- the kind of network it was made for (`Computer.tipoRed`), which stays when it joins another network
    network_kind INTEGER NOT NULL,
    -- player home network used for Ethernet (`PlayerConfigOS.rentalHomeIP`)
    rental_home_ip TEXT NOT NULL DEFAULT '',
    UNIQUE (parent_id, parent_seq)
);
CREATE INDEX IF NOT EXISTS computers_network ON computers (network_id, local_ip);
CREATE INDEX IF NOT EXISTS computers_local_ip ON computers (local_ip);
CREATE INDEX IF NOT EXISTS computers_router ON computers (router_id);

-- what only a router or switch has, keyed by its computer; a LAN router without Wi-Fi has no ESSID and BSSID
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


-- hardware parts (`ItemHardware`), one table per kind (`Hardware.TypeHardware`); every computer with a part references
-- its row through `computer_hardware`
CREATE TABLE IF NOT EXISTS hard_disks (
    id             INTEGER PRIMARY KEY,
    name           TEXT NOT NULL,
    quality        INTEGER NOT NULL,
    required_power REAL NOT NULL,
    speed          INTEGER NOT NULL,
    size_mb        REAL NOT NULL,
    UNIQUE (name, quality, required_power, speed, size_mb)
);

CREATE TABLE IF NOT EXISTS cpus (
    id             INTEGER PRIMARY KEY,
    name           TEXT NOT NULL,
    quality        INTEGER NOT NULL,
    required_power REAL NOT NULL,
    speed          REAL NOT NULL,
    cores          INTEGER NOT NULL,
    socket         TEXT NOT NULL,
    UNIQUE (name, quality, required_power, speed, cores, socket)
);

CREATE TABLE IF NOT EXISTS power_supplies (
    id      INTEGER PRIMARY KEY,
    name    TEXT NOT NULL,
    quality INTEGER NOT NULL,
    power   INTEGER NOT NULL,
    UNIQUE (name, quality, power)
);

CREATE TABLE IF NOT EXISTS motherboards (
    id             INTEGER PRIMARY KEY,
    name           TEXT NOT NULL,
    quality        INTEGER NOT NULL,
    required_power REAL NOT NULL,
    cpu_slots      INTEGER NOT NULL,
    cpu_socket     TEXT NOT NULL,
    ram_model      INTEGER NOT NULL,
    ram_slots      INTEGER NOT NULL,
    max_ram_mb     INTEGER NOT NULL,
    pci_slots      INTEGER NOT NULL,
    UNIQUE (name, quality, required_power, cpu_slots, cpu_socket, ram_model, ram_slots, max_ram_mb, pci_slots)
);

CREATE TABLE IF NOT EXISTS rams (
    id             INTEGER PRIMARY KEY,
    name           TEXT NOT NULL,
    quality        INTEGER NOT NULL,
    required_power REAL NOT NULL,
    memory_mb      INTEGER NOT NULL,
    model          INTEGER NOT NULL,
    UNIQUE (name, quality, required_power, memory_mb, model)
);

-- network cards (`Hardware.NetworkDevice`, a PCI card)
CREATE TABLE IF NOT EXISTS net_cards (
    id              INTEGER PRIMARY KEY,
    name            TEXT NOT NULL,
    quality         INTEGER NOT NULL,
    required_power  REAL NOT NULL,
    wifi            INTEGER NOT NULL,
    monitor_support INTEGER NOT NULL,
    UNIQUE (name, quality, required_power, wifi, monitor_support)
);

CREATE TABLE IF NOT EXISTS gpus (
    id             INTEGER PRIMARY KEY,
    name           TEXT NOT NULL,
    quality        INTEGER NOT NULL,
    required_power REAL NOT NULL,
    hashrate       REAL NOT NULL,
    UNIQUE (name, quality, required_power, hashrate)
);

-- a part installed in a computer: `hardware_id` is a row of the table `kind` names. Health is the installed part's;
-- order of installation names network interfaces (eth0, wlan0 and so on)
CREATE TABLE IF NOT EXISTS computer_hardware (
    id          INTEGER PRIMARY KEY,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    kind        INTEGER NOT NULL,
    hardware_id INTEGER NOT NULL,
    health      REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS computer_hardware_computer ON computer_hardware (computer_id, kind, id);

-- the state of an installed network card
CREATE TABLE IF NOT EXISTS computer_net_cards (
    computer_hardware_id INTEGER PRIMARY KEY REFERENCES computer_hardware(id) ON DELETE CASCADE,
    active               INTEGER NOT NULL,
    monitor_enabled      INTEGER NOT NULL
);

-- the Wi-Fi networks a computer connected to, oldest first (`ConfigOS.savedNetworks`): the last is the most recent,
-- which the player's computer connects to again when it starts
CREATE TABLE IF NOT EXISTS computer_saved_networks (
    id            INTEGER PRIMARY KEY,
    computer_id   INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    bssid         TEXT NOT NULL,
    essid         TEXT NOT NULL,
    password_hash TEXT NOT NULL REFERENCES passwords(hash),
    public_ip     TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS computer_saved_networks_computer ON computer_saved_networks (computer_id, id);

CREATE TABLE IF NOT EXISTS computer_users (
    id            INTEGER PRIMARY KEY,
    computer_id   INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    name          TEXT NOT NULL,
    password_hash TEXT NOT NULL REFERENCES passwords(hash),
    person_id     INTEGER REFERENCES persons(id) ON DELETE SET NULL,
    deletable     INTEGER NOT NULL,
    UNIQUE (computer_id, name)
);
CREATE INDEX IF NOT EXISTS computer_users_password ON computer_users (password_hash);
CREATE INDEX IF NOT EXISTS computer_users_person ON computer_users (person_id);

CREATE TABLE IF NOT EXISTS user_groups (
    id      INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES computer_users(id) ON DELETE CASCADE,
    name    TEXT NOT NULL,
    UNIQUE (user_id, name)
);

-- a service's port; its version is its library's
CREATE TABLE IF NOT EXISTS computer_ports (
    id          INTEGER PRIMARY KEY,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    number      INTEGER NOT NULL,
    service     INTEGER NOT NULL,
    library_id  INTEGER NOT NULL REFERENCES libraries(id),
    closed      INTEGER NOT NULL,
    visible     INTEGER NOT NULL,
    UNIQUE (computer_id, number)
);
CREATE INDEX IF NOT EXISTS computer_ports_service ON computer_ports (computer_id, service);

-- a router's public port forwarded to a device's port
CREATE TABLE IF NOT EXISTS port_forwards (
    router_id INTEGER NOT NULL REFERENCES routers(computer_id) ON DELETE CASCADE,
    number    INTEGER NOT NULL,
    port_id   INTEGER NOT NULL REFERENCES computer_ports(id) ON DELETE CASCADE,
    PRIMARY KEY (router_id, number)
);
CREATE INDEX IF NOT EXISTS port_forwards_port ON port_forwards (port_id);

-- volatile at open, except system processes, service daemons and reverse-shell clients
CREATE TABLE IF NOT EXISTS computer_processes (
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    pid         INTEGER NOT NULL,
    user        TEXT NOT NULL,
    name        TEXT NOT NULL,
    cpu         REAL NOT NULL,
    ram_mb      REAL NOT NULL,
    protected   INTEGER NOT NULL,
    service     INTEGER,
    terminal    INTEGER NOT NULL,
    PRIMARY KEY (computer_id, pid)
);

-- volatile at open, except NPC logins
CREATE TABLE IF NOT EXISTS computer_sessions (
    id          INTEGER PRIMARY KEY,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    user        TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS computer_sessions_computer ON computer_sessions (computer_id, id);


CREATE TABLE IF NOT EXISTS nodes (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    computer_id      INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    parent_id        INTEGER REFERENCES nodes(id) ON DELETE CASCADE,
    path             TEXT NOT NULL,
    -- order among the parent's children; a move appends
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
    -- a built program's source map as JSON: its sources and mappings `[first, last, source, line]`
    -- (`Archivo.helperImport`)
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

-- a library file's library; many files share one
CREATE TABLE IF NOT EXISTS node_libraries (
    node_id    INTEGER PRIMARY KEY REFERENCES nodes(id) ON DELETE CASCADE,
    library_id INTEGER NOT NULL REFERENCES libraries(id)
);
CREATE INDEX IF NOT EXISTS node_libraries_library ON node_libraries (library_id);

-- scheduled work; each kind's data is in its own table, whose row a deleted computer, NPC or coin removes: the runner
-- then deletes the routine
CREATE TABLE IF NOT EXISTS routines (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    at   INTEGER NOT NULL,
    kind TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS routines_due ON routines (at, id);

CREATE TABLE IF NOT EXISTS world_meta (
    id                     INTEGER PRIMARY KEY CHECK (id = 0),
    seed                   INTEGER NOT NULL,
    rng_state              INTEGER NOT NULL,
    -- 0 once a game over deleted the player's computer (`Database.GameOver`)
    player_computer_id     INTEGER NOT NULL,
    player_person_id       INTEGER NOT NULL REFERENCES persons(id),
    elapsed_seconds        INTEGER NOT NULL,
    clock_carry            INTEGER NOT NULL,
    -- `InfoGen.WorldSecret`: what licence plates and the game's other derived values are keyed by.
    world_secret           BLOB NOT NULL
);
CREATE TABLE IF NOT EXISTS bank_accounts (
    number        TEXT PRIMARY KEY,
    password_hash TEXT NOT NULL REFERENCES passwords(hash),
    money         REAL NOT NULL
);

-- the ten most recent credits, debits and failed monthly payments (`BankAccount.Transaccion`)
CREATE TABLE IF NOT EXISTS bank_transactions (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    bank_number TEXT NOT NULL REFERENCES bank_accounts(number) ON DELETE CASCADE,
    account     TEXT NOT NULL,
    amount      INTEGER NOT NULL,
    reason      TEXT NOT NULL,
    date        TEXT NOT NULL,
    success     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS bank_transactions_account ON bank_transactions (bank_number, id);

-- one recurring payment of each kind per account (`BankSubs.Payment`)
CREATE TABLE IF NOT EXISTS bank_subscriptions (
    bank_number     TEXT NOT NULL REFERENCES bank_accounts(number) ON DELETE CASCADE,
    kind            INTEGER NOT NULL,
    amount          INTEGER NOT NULL,
    next_payment_at INTEGER NOT NULL,
    PRIMARY KEY (bank_number, kind)
);

-- the public addresses of the networks a subscription charges for (`BankSubs.Payment.publicIps`), in the order they
-- were added
CREATE TABLE IF NOT EXISTS bank_subscription_networks (
    bank_number TEXT NOT NULL REFERENCES bank_accounts(number) ON DELETE CASCADE,
    kind        INTEGER NOT NULL,
    seq         INTEGER NOT NULL,
    public_ip   TEXT NOT NULL,
    PRIMARY KEY (bank_number, kind, seq)
);

-- one optional bank account per person (`Persona.bankAccount`), owned by economy
CREATE TABLE IF NOT EXISTS person_banks (
    person_id   INTEGER PRIMARY KEY REFERENCES persons(id) ON DELETE CASCADE,
    bank_number TEXT NOT NULL REFERENCES bank_accounts(number) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS coins (
    id                    INTEGER PRIMARY KEY AUTOINCREMENT,
    name                  TEXT NOT NULL UNIQUE,
    creator_user          TEXT NOT NULL,
    creator_password_hash TEXT NOT NULL REFERENCES passwords(hash),
    address               TEXT NOT NULL,
    mining_cycle          REAL NOT NULL,
    reward                REAL NOT NULL,
    mined_coins           REAL NOT NULL,
    max_supply            REAL NOT NULL,
    price                 REAL NOT NULL,
    last_cycle_at         INTEGER
);
CREATE INDEX IF NOT EXISTS coins_creator ON coins (creator_user, id);

CREATE TABLE IF NOT EXISTS coin_prices (
    id      INTEGER PRIMARY KEY,
    coin_id INTEGER NOT NULL REFERENCES coins(id) ON DELETE CASCADE,
    price   REAL NOT NULL,
    date    TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS coin_prices_coin ON coin_prices (coin_id, id);

-- distinct prices waiting for the daily `Coin.UpdateMoneyValue` (`Coin.lastTransactions`)
-- The trades since a coin's last price update: their total value and coin count (`Coin.pendingTransactionsValue`,
-- `pendingTransactionsAmount`).
CREATE TABLE IF NOT EXISTS coin_pending_trades (
    coin_id INTEGER PRIMARY KEY REFERENCES coins(id) ON DELETE CASCADE,
    value   INTEGER NOT NULL,
    amount  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS wallets (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    user              TEXT NOT NULL UNIQUE,
    password_hash     TEXT NOT NULL REFERENCES passwords(hash),
    pin               TEXT NOT NULL,
    bank_number       TEXT NOT NULL REFERENCES bank_accounts(number),
    password_reset_at INTEGER
);

CREATE TABLE IF NOT EXISTS wallet_balances (
    id        INTEGER PRIMARY KEY,
    wallet_id INTEGER NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
    coin_id   INTEGER NOT NULL REFERENCES coins(id) ON DELETE CASCADE,
    amount    REAL NOT NULL,
    UNIQUE (wallet_id, coin_id)
);
CREATE INDEX IF NOT EXISTS wallet_balances_coin ON wallet_balances (coin_id);

CREATE TABLE IF NOT EXISTS subwallets (
    id            INTEGER PRIMARY KEY,
    coin_id       INTEGER NOT NULL REFERENCES coins(id) ON DELETE CASCADE,
    user          TEXT NOT NULL,
    password_hash TEXT NOT NULL REFERENCES passwords(hash),
    balance       REAL NOT NULL,
    info          TEXT NOT NULL,
    wallet_id     INTEGER NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
    UNIQUE (coin_id, user)
);

-- the game keeps one transaction per sub-wallet (`HistTransaction`)
CREATE TABLE IF NOT EXISTS subwallet_transactions (
    subwallet_id INTEGER PRIMARY KEY REFERENCES subwallets(id) ON DELETE CASCADE,
    counterparty TEXT NOT NULL,
    amount       REAL NOT NULL,
    direction    INTEGER NOT NULL,
    date         TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS offers (
    id        INTEGER PRIMARY KEY,
    coin_id   INTEGER NOT NULL REFERENCES coins(id) ON DELETE CASCADE,
    wallet_id INTEGER NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
    subwallet TEXT NOT NULL,
    sell      INTEGER NOT NULL,
    price     REAL NOT NULL,
    amount    REAL NOT NULL,
    UNIQUE (coin_id, wallet_id)
);
CREATE INDEX IF NOT EXISTS offers_book ON offers (coin_id, sell, id);

-- programs mining a coin through a sub-wallet on a computer (`BlockchainSystem.pcInfo`); volatile at open
CREATE TABLE IF NOT EXISTS mining_subscribers (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    coin_id      INTEGER NOT NULL REFERENCES coins(id) ON DELETE CASCADE,
    subwallet_id INTEGER NOT NULL REFERENCES subwallets(id) ON DELETE CASCADE,
    computer_id  INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS mining_subscribers_coin ON mining_subscribers (coin_id, id);
CREATE INDEX IF NOT EXISTS mining_subscribers_computer ON mining_subscribers (computer_id);

CREATE TABLE IF NOT EXISTS routine_mining_rounds (
    routine_id INTEGER PRIMARY KEY REFERENCES routines(id) ON DELETE CASCADE,
    coin_id    INTEGER NOT NULL UNIQUE REFERENCES coins(id) ON DELETE CASCADE
);

-- the timer of a subscription's next payment (`BankSubs.Payment.WaitUntilPayment`); a subscription with no row here is not
-- waiting for its payment
CREATE TABLE IF NOT EXISTS routine_payments (
    routine_id  INTEGER PRIMARY KEY REFERENCES routines(id) ON DELETE CASCADE,
    bank_number TEXT NOT NULL,
    kind        INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS routine_payments_subscription ON routine_payments (bank_number, kind);

CREATE TABLE IF NOT EXISTS routine_daily_upkeep (
    routine_id INTEGER PRIMARY KEY REFERENCES routines(id) ON DELETE CASCADE
);

-- `npc_contents` is `UserMail.npcContentsGenerated`: whether an NPC account's mails were drawn, which happens once
CREATE TABLE IF NOT EXISTS mail_accounts (
    address       TEXT PRIMARY KEY,
    password_hash TEXT NOT NULL REFERENCES passwords(hash),
    npc_contents  INTEGER NOT NULL DEFAULT 0
);

-- one optional mail account per person (`Persona.email`), owned by NPC mail
CREATE TABLE IF NOT EXISTS person_mail (
    person_id INTEGER PRIMARY KEY REFERENCES persons(id) ON DELETE CASCADE,
    address   TEXT NOT NULL REFERENCES mail_accounts(address) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS emails (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    address TEXT NOT NULL REFERENCES mail_accounts(address) ON DELETE CASCADE,
    sender  TEXT NOT NULL,
    subject TEXT NOT NULL,
    body    TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS emails_inbox ON emails (address, id);

-- the messages after the first of a mail thread (`UserMail.Mail.messages`), in the order added
CREATE TABLE IF NOT EXISTS email_replies (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    email_id INTEGER NOT NULL REFERENCES emails(id) ON DELETE CASCADE,
    body     TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS email_replies_thread ON email_replies (email_id, id);

CREATE TABLE IF NOT EXISTS mail_spam (
    address      TEXT PRIMARY KEY REFERENCES mail_accounts(address) ON DELETE CASCADE,
    player_pc_id TEXT NOT NULL DEFAULT '',
    filter       INTEGER NOT NULL DEFAULT 1,
    blacklist    TEXT NOT NULL DEFAULT '[]'
);

-- a network's administrator (`NetworkLan.adminInfo`), one of its NPCs when it was generated
CREATE TABLE IF NOT EXISTS network_admins (
    network_id       INTEGER PRIMARY KEY REFERENCES networks(id) ON DELETE CASCADE,
    person_id        INTEGER REFERENCES persons(id) ON DELETE SET NULL,
    intelligence     INTEGER NOT NULL,
    pc_experience    INTEGER NOT NULL,
    work_performance INTEGER NOT NULL,
    dead_or_fired    INTEGER NOT NULL
);

-- an NPC whose `dead_at` world second passed is dead (`NpcInfo.IsDead`); `job_role` is the game's `JobRole` number,
-- `work_performance` its `NpcInfo.WorkStatus` number, `company_align` its `NpcInfo.CompanyAlign` number and
-- `day_zero_contact` the mail address of its `NpcInfo.dayZeroContact`,
-- `hire_time` the world second of its hiring, `forced_login_until` the one its forced login lasts to; its schedule
-- (`NpcInfo.schedule`) in seconds from midnight: when its two work blocks start (the second beyond 24 hours on the
-- night shift) and when it walks to the appliance
CREATE TABLE IF NOT EXISTS npcs (
    person_id            INTEGER PRIMARY KEY REFERENCES persons(id) ON DELETE CASCADE,
    user_id              INTEGER NOT NULL UNIQUE REFERENCES computer_users(id) ON DELETE CASCADE,
    online               INTEGER NOT NULL,
    has_rumor            INTEGER NOT NULL DEFAULT 0,
    dead_at              INTEGER,
    job_role             INTEGER NOT NULL DEFAULT 0,
    license_plate        TEXT,
    fired                INTEGER NOT NULL DEFAULT 0,
    hire_time            INTEGER,
    forced_login_until   INTEGER,
    schedule_work1_start INTEGER NOT NULL,
    schedule_work2_start INTEGER NOT NULL,
    walk_to_appliance    INTEGER NOT NULL,
    wake_up_time         INTEGER,
    late_strikes         INTEGER NOT NULL DEFAULT 0,
    day_alarm            INTEGER NOT NULL DEFAULT 0,
    alarm_hour           INTEGER NOT NULL DEFAULT 0,
    alarm_minute         INTEGER NOT NULL DEFAULT 0,
    alarm_modified       INTEGER NOT NULL DEFAULT 0,
    alarm_deleted        INTEGER NOT NULL DEFAULT 0,
    work_performance     INTEGER NOT NULL DEFAULT 2,
    company_align        INTEGER NOT NULL DEFAULT 0,
    day_zero_contact     TEXT,
    zero_day_index       INTEGER
);

-- an open job position of a network's company (`NpcHiring.availJobs`): the computer of the NPC who left it, by role,
-- filled in the order opened
CREATE TABLE IF NOT EXISTS vacancies (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    network_id  INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    job_role    INTEGER NOT NULL,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE
);

-- the administrator a rented server's network hired (`NetworkLan.superAdminRental`), an NPC of another network
CREATE TABLE IF NOT EXISTS rental_admins (
    network_id INTEGER PRIMARY KEY REFERENCES networks(id) ON DELETE CASCADE,
    person_id  INTEGER NOT NULL REFERENCES persons(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS routine_npc_switches (
    routine_id INTEGER PRIMARY KEY REFERENCES routines(id) ON DELETE CASCADE,
    npc_id     INTEGER NOT NULL UNIQUE REFERENCES npcs(person_id) ON DELETE CASCADE
);

-- a guild (`Guilds.Guild`): `bank_account` is the account its company shares are held under and `player_member`
-- whether the player is one of its members; `crown_shield_public_ip` is the address its CrownShield protects
CREATE TABLE IF NOT EXISTS guilds (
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

-- the player's owner membership of a guild (`Guild.Member.isOwner`); absent for other members
CREATE TABLE IF NOT EXISTS guild_player_owners (
    guild_id INTEGER PRIMARY KEY REFERENCES guilds(id) ON DELETE CASCADE
);

-- the companies a guild invested in (`Guild.investedCompanies`)
CREATE TABLE IF NOT EXISTS guild_companies (
    guild_id   INTEGER NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    network_id INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    PRIMARY KEY (guild_id, network_id)
);

-- the companies a guild turned Admin Restore off for (`Guild.adminRestoreDisabledCompanies`)
CREATE TABLE IF NOT EXISTS guild_admin_restore_disabled (
    guild_id   INTEGER NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    network_id INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    PRIMARY KEY (guild_id, network_id)
);

-- a guild's penalty for a company whose administrator is missing (`Guild.adminAbsencePenalties`); `recovery_day` is the
-- world day recovery started
CREATE TABLE IF NOT EXISTS guild_admin_absences (
    guild_id     INTEGER NOT NULL REFERENCES guilds(id) ON DELETE CASCADE,
    network_id   INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    percent      INTEGER NOT NULL,
    recovery_day INTEGER,
    recovering   INTEGER NOT NULL,
    PRIMARY KEY (guild_id, network_id)
);

-- the shares bank accounts hold of a company, in the order they first bought (`StocksCompany.stocks`)
CREATE TABLE IF NOT EXISTS company_shares (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    network_id   INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    bank_account TEXT NOT NULL,
    shares       INTEGER NOT NULL,
    UNIQUE (network_id, bank_account)
);

-- a company's stock-market state: the seed its share price is drawn from (`NetworkLan.seed`; absent when the world
-- derives it) and the world second its DDoS ranking penalty ends (`StocksCompany.ddosRankingPenaltyUntil`)
CREATE TABLE IF NOT EXISTS company_market (
    network_id INTEGER PRIMARY KEY REFERENCES networks(id) ON DELETE CASCADE,
    seed       INTEGER,
    ddos_until INTEGER NOT NULL DEFAULT 0
);

-- the networks a guild's CrownShield protects (`Database.CrownShieldNetworks`)
CREATE TABLE IF NOT EXISTS crown_shield_networks (
    public_ip  TEXT PRIMARY KEY,
    guild_name TEXT NOT NULL UNIQUE
);

-- the guild leading the ranking and since when (`Guilds.crownCandidateGuildName`, `Guilds.crownCandidateSince`)
CREATE TABLE IF NOT EXISTS crown_state (
    id        INTEGER PRIMARY KEY CHECK (id = 0),
    candidate TEXT NOT NULL,
    since     INTEGER NOT NULL
);

-- an active trace (`ActiveTraceSystem.ActiveTrace`): the administrator `admin_id` of `computer_id`'s network traces the
-- player, whose program `terminal` caused it, until the world second `ends_at`
CREATE TABLE IF NOT EXISTS active_traces (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    admin_id    INTEGER NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    terminal    INTEGER NOT NULL,
    ends_at     INTEGER NOT NULL
);

-- the computers a passive trace goes through, in order (`PassiveTrace.nextRemoteNetID`)
CREATE TABLE IF NOT EXISTS passive_traces (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    computer_id INTEGER NOT NULL UNIQUE REFERENCES computers(id) ON DELETE CASCADE
);

-- the player's strikes (`PlayerHelperServer.gameOverCont`), the generation of the token their log entries carry
-- (`Database.UpdatePlayerTokenTrace`) and how far the passive trace is: `stage` 0 waits to look at the first
-- computer, 1 to read its log, 2 for the next bounce, from `from_ip` to `to_ip` for the connection of `origin_id`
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

CREATE TABLE IF NOT EXISTS routine_active_traces (
    routine_id INTEGER PRIMARY KEY REFERENCES routines(id) ON DELETE CASCADE,
    trace_id   INTEGER NOT NULL UNIQUE REFERENCES active_traces(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS routine_passive_traces (
    routine_id INTEGER PRIMARY KEY REFERENCES routines(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS repositories (
    address TEXT PRIMARY KEY
);

-- a repository's package: a library kind, installed at its newest version, or a program
CREATE TABLE IF NOT EXISTS repository_packages (
    id          INTEGER PRIMARY KEY,
    address     TEXT NOT NULL REFERENCES repositories(address) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    description TEXT NOT NULL,
    library     INTEGER,
    UNIQUE (address, name)
);

CREATE TABLE IF NOT EXISTS routine_service_restarts (
    routine_id  INTEGER PRIMARY KEY REFERENCES routines(id) ON DELETE CASCADE,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    service     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS routine_service_restarts_computer ON routine_service_restarts (computer_id);

-- programs sniffing the network of a computer's router (`NetworkLan.SnifferStart`); volatile at open
CREATE TABLE IF NOT EXISTS sniffer_subscribers (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    router_id   INTEGER REFERENCES routers(computer_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS sniffer_subscribers_router ON sniffer_subscribers (router_id, id);

-- A script flooding `computer_id` from the public address `origin`, until it stops (`FloodSystem`). Only the first
-- flood of an address on a computer is `counted` towards the computer's reboot.
CREATE TABLE IF NOT EXISTS flood_subscribers (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE,
    origin      TEXT NOT NULL,
    counted     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS flood_subscribers_computer ON flood_subscribers (computer_id, origin);
-- police traffic data of a network
-- a network's traffic-camera state (`TrafficNet`); a network without a row has none of it set
CREATE TABLE IF NOT EXISTS traffic_networks (
    network_id     INTEGER PRIMARY KEY REFERENCES networks(id) ON DELETE CASCADE,
    credentials_id INTEGER REFERENCES persons(id) ON DELETE SET NULL,
    override_enabled INTEGER NOT NULL,
    override_used    INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS smart_appliances (
    computer_id          INTEGER PRIMARY KEY REFERENCES computers(id) ON DELETE CASCADE,
    model                TEXT NOT NULL,
    required_power       INTEGER NOT NULL,
    required_temperature INTEGER NOT NULL,
    power                INTEGER NOT NULL,
    temperature          INTEGER NOT NULL,
    alarm                INTEGER NOT NULL,
    override_enabled     INTEGER NOT NULL,
    -- the world second its hardware works again after an accident (`SmartAppConfigOS.brokenUntil`)
    broken_until         INTEGER NOT NULL
);

-- one row: the world second when police traffic cameras work again after an accident
CREATE TABLE IF NOT EXISTS traffic_state (
    id             INTEGER PRIMARY KEY CHECK (id = 0),
    cooldown_until INTEGER
);
-- the exploits the hack shop sells for each library version (`VersionsControl.exploits`): what the game draws at
-- random when it makes one, and whether its weakness was patched, as everything else follows from the library's
-- weaknesses
CREATE TABLE IF NOT EXISTS library_exploits (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    library_id   INTEGER NOT NULL REFERENCES libraries(id) ON DELETE CASCADE,
    hidden       INTEGER NOT NULL,
    patched      INTEGER NOT NULL DEFAULT 0,
    zone_address TEXT NOT NULL,
    unsec_value  TEXT NOT NULL,
    name         TEXT NOT NULL,
    part         TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS library_exploits_library ON library_exploits (library_id, id);

-- which of a library version's exploits have been made: those of its visible zones when the version appeared, those
-- of its hidden zones when a newer version replaced it (`VersionsControl.GeneraHideExploit`)
CREATE TABLE IF NOT EXISTS library_exploit_batches (
    library_id INTEGER NOT NULL REFERENCES libraries(id) ON DELETE CASCADE,
    hidden     INTEGER NOT NULL,
    PRIMARY KEY (library_id, hidden)
);

CREATE TABLE IF NOT EXISTS memory_zones (
    id         INTEGER PRIMARY KEY,
    library_id INTEGER NOT NULL REFERENCES libraries(id) ON DELETE CASCADE,
    address    TEXT NOT NULL,
    hide       INTEGER NOT NULL,
    UNIQUE (library_id, address)
);

CREATE TABLE IF NOT EXISTS weaknesses (
    id                 INTEGER PRIMARY KEY,
    zone_id            INTEGER NOT NULL REFERENCES memory_zones(id) ON DELETE CASCADE,
    remote             INTEGER NOT NULL,
    unsec_value        TEXT NOT NULL,
    details            TEXT NOT NULL,
    reward             INTEGER NOT NULL,
    user               TEXT NOT NULL,
    required_library   INTEGER,
    required_version   TEXT NOT NULL,
    metaxploit_version TEXT NOT NULL,
    num_register_users INTEGER NOT NULL,
    num_port_forward   INTEGER NOT NULL,
    num_conn_gateway   INTEGER NOT NULL,
    path_exist         TEXT NOT NULL,
    random_path        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS weakness_requirements (
    id          INTEGER PRIMARY KEY,
    weakness_id INTEGER NOT NULL REFERENCES weaknesses(id) ON DELETE CASCADE,
    requirement INTEGER NOT NULL,
    UNIQUE (weakness_id, requirement)
);

-- the library versions the world keeps per kind, oldest first, which new computers can start with
-- (`VersionsControl.allLibs`)
CREATE TABLE IF NOT EXISTS saved_library_versions (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    kind       INTEGER NOT NULL,
    library_id INTEGER NOT NULL REFERENCES libraries(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS saved_library_versions_kind ON saved_library_versions (kind, id);

-- how often the weaknesses of the newest version of a library kind were used (`Vulnerabilidad.helperHackResult.vecesUsado`
-- in `VersionsControl.lastLibs`); not saved with the world, so volatile at open
CREATE TABLE IF NOT EXISTS library_weakness_uses (
    kind        INTEGER NOT NULL,
    address     TEXT NOT NULL,
    unsec_value TEXT NOT NULL,
    uses        INTEGER NOT NULL,
    PRIMARY KEY (kind, address, unsec_value)
);

-- how often the weaknesses of a memory zone of the newest version of a library kind were renewed
-- (`Library.MemoryZone.timesPatched`)
CREATE TABLE IF NOT EXISTS library_zone_patches (
    kind          INTEGER NOT NULL,
    address       TEXT NOT NULL,
    times_patched INTEGER NOT NULL,
    PRIMARY KEY (kind, address)
);

-- the players whose report of a weakness the next check for library versions has not processed yet
-- (`VersionsControl.playerIds`); not saved with the world, so volatile at open
CREATE TABLE IF NOT EXISTS library_reporters (
    player INTEGER PRIMARY KEY
);

-- a reverse shell its client process keeps open to a router
CREATE TABLE IF NOT EXISTS reverse_shells (
    id          INTEGER PRIMARY KEY,
    router_id   INTEGER NOT NULL REFERENCES routers(computer_id) ON DELETE CASCADE,
    computer_id INTEGER NOT NULL,
    pid         INTEGER NOT NULL,
    port        INTEGER NOT NULL,
    user        TEXT NOT NULL,
    created_at  INTEGER NOT NULL,
    FOREIGN KEY (computer_id, pid) REFERENCES computer_processes(computer_id, pid) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS reverse_shells_router ON reverse_shells (router_id, id);

-- the library a network's administrator reported as the newest of its kind (`NetworkLan.reportedLibUpdates`): its
-- computers' library files of that kind take it when they are restored, and computers made after it start with it
CREATE TABLE IF NOT EXISTS network_library_updates (
    network_id INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    kind       INTEGER NOT NULL,
    library_id INTEGER NOT NULL REFERENCES libraries(id),
    PRIMARY KEY (network_id, kind)
);

-- the saved version chosen by each network's router node (`HelperLibVersions.libVersions`)
CREATE TABLE IF NOT EXISTS network_library_choices (
    network_id INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    kind       INTEGER NOT NULL,
    library_id INTEGER NOT NULL REFERENCES libraries(id),
    PRIMARY KEY (network_id, kind)
);

-- patch state saved with each library file; its challenge is derived from its library and the world clock
CREATE TABLE IF NOT EXISTS debug_libraries (
    node_id       INTEGER PRIMARY KEY REFERENCES nodes(id) ON DELETE CASCADE,
    patch_seed    INTEGER,
    auto_patch_at INTEGER,
    num_patches   INTEGER NOT NULL DEFAULT 0
);

-- saved zero-day rumor offers and their first-buyer credential bindings
CREATE TABLE IF NOT EXISTS zero_day_state (
    id    INTEGER PRIMARY KEY,
    state TEXT NOT NULL
);

-- the coupons of the player's computer that pay for shop items (`PlayerConfigOS.cupones`); a computer with no row has the
-- ten every new player starts with
CREATE TABLE IF NOT EXISTS player_coupons (
    computer_id INTEGER PRIMARY KEY REFERENCES computers(id) ON DELETE CASCADE,
    coupons     INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS routine_library_checks (
    routine_id INTEGER PRIMARY KEY REFERENCES routines(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS ctf_accounts (
    person_id     INTEGER PRIMARY KEY REFERENCES persons(id) ON DELETE CASCADE,
    user          TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL REFERENCES passwords(hash)
);

CREATE TABLE IF NOT EXISTS ctf_events (
    name           TEXT PRIMARY KEY,
    creator_id     INTEGER NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    user           TEXT NOT NULL,
    password_hash  TEXT NOT NULL REFERENCES passwords(hash),
    description    TEXT NOT NULL,
    public_address TEXT NOT NULL,
    creator_name   TEXT NOT NULL,
    mail_content   TEXT NOT NULL,
    -- rating sums and vote count; 3, 3 and 1 until the first rating (`CTF_Event`)
    quality_rank    INTEGER NOT NULL DEFAULT 3,
    difficulty_rank INTEGER NOT NULL DEFAULT 3,
    num_votes       INTEGER NOT NULL DEFAULT 1,
    is_rated        INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS ctf_events_creator ON ctf_events (creator_id, name);

CREATE TABLE IF NOT EXISTS ctf_players (
    event_name      TEXT NOT NULL REFERENCES ctf_events(name) ON DELETE CASCADE,
    person_id       INTEGER NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    completed       INTEGER NOT NULL,
    quality_rate    INTEGER NOT NULL DEFAULT 0,
    difficulty_rate INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (event_name, person_id)
);

