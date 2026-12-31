//! Enum columns store discriminants, flags 0 or 1; a table may reference only tables registered before it.

mod accounts;
mod computer_state;
mod computers;
mod files;
mod hardware;
mod libraries;
mod networks;
mod world;

use greyhack_world_storage::TableSet;

pub const PASSWORD_TABLES: TableSet = accounts::PASSWORD;
pub const PERSON_TABLES: TableSet = accounts::PERSON;
pub const BASE_TABLES: [TableSet; 6] = [
    libraries::TABLES,
    networks::TABLES,
    computers::TABLES,
    hardware::TABLES,
    computer_state::TABLES,
    files::TABLES,
];

pub const CORE_TABLES: [TableSet; 8] = [
    accounts::PASSWORD,
    accounts::PERSON,
    libraries::TABLES,
    networks::TABLES,
    computers::TABLES,
    hardware::TABLES,
    computer_state::TABLES,
    files::TABLES,
];

/// Register after the tables whose rows the world stores state for.
pub const WORLD_META_TABLES: TableSet = world::TABLES;

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
