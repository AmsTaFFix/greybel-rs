use greyhack_world_storage::TableSet;

pub(crate) const GROUP: TableSet = TableSet::new(
    "-- Grey Hack `NetworkLan.adminInfo`, one of the network's NPCs at generation.
CREATE TABLE IF NOT EXISTS network_admins (
    network_id       INTEGER PRIMARY KEY REFERENCES networks(id) ON DELETE CASCADE,
    person_id        INTEGER REFERENCES persons(id) ON DELETE SET NULL,
    intelligence     INTEGER NOT NULL,
    pc_experience    INTEGER NOT NULL,
    work_performance INTEGER NOT NULL,
    dead_or_fired    INTEGER NOT NULL
);

-- Grey Hack `NpcInfo` codes in job_role, work_performance and company_align; schedule columns are seconds
-- from midnight, with work2 beyond 24 hours on the night shift.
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
    late_strikes         INTEGER NOT NULL DEFAULT 0,
    alarm_hour           INTEGER NOT NULL DEFAULT 0,
    alarm_minute         INTEGER NOT NULL DEFAULT 0,
    alarm_modified       INTEGER NOT NULL DEFAULT 0,
    alarm_deleted        INTEGER NOT NULL DEFAULT 0,
    work_performance     INTEGER NOT NULL DEFAULT 2,
    company_align        INTEGER NOT NULL DEFAULT 0,
    day_zero_contact     TEXT,
    zero_day_index       INTEGER,
    late_until           INTEGER
);

-- Grey Hack `NpcHiring.availJobs`: computer of the NPC who left; filled in the order opened.
CREATE TABLE IF NOT EXISTS vacancies (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    network_id  INTEGER NOT NULL REFERENCES networks(id) ON DELETE CASCADE,
    job_role    INTEGER NOT NULL,
    computer_id INTEGER NOT NULL REFERENCES computers(id) ON DELETE CASCADE
);

-- Grey Hack `NetworkLan.superAdminRental`: an NPC of another network.
CREATE TABLE IF NOT EXISTS rental_admins (
    network_id INTEGER PRIMARY KEY REFERENCES networks(id) ON DELETE CASCADE,
    person_id  INTEGER NOT NULL REFERENCES persons(id) ON DELETE CASCADE
);

",
    &[
    "network_admins",
    "npcs",
    "vacancies",
    "rental_admins",
    ],
);
