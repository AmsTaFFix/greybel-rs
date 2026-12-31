#![cfg_attr(
    feature = "game",
    expect(
        clippy::too_many_lines,
        reason = "Game parity tests and snapshot construction read top to bottom"
    )
)]

#[cfg(feature = "game")]
mod game;
#[cfg(feature = "game")]
mod parity_appliance_edges;
#[cfg(feature = "game")]
mod parity_apt;
#[cfg(feature = "game")]
mod parity_bank_payments;
#[cfg(feature = "game")]
mod parity_blockchain;
#[cfg(feature = "game")]
mod parity_builds;
#[cfg(feature = "game")]
mod parity_close_logs;
#[cfg(feature = "game")]
mod parity_computers;
#[cfg(feature = "game")]
mod parity_crypto;
#[cfg(feature = "game")]
mod parity_ctf;
#[cfg(feature = "game")]
mod parity_debug_libraries;
#[cfg(feature = "game")]
mod parity_devices;
#[cfg(feature = "game")]
mod parity_economy_edges;
#[cfg(feature = "game")]
mod parity_exploit_shop;
#[cfg(feature = "game")]
mod parity_game_over;
#[cfg(feature = "game")]
mod parity_guilds;
#[cfg(feature = "game")]
mod parity_lan_devices;
#[cfg(feature = "game")]
mod parity_language;
#[cfg(feature = "game")]
mod parity_library_history;
#[cfg(feature = "game")]
mod parity_library_updates;
#[cfg(feature = "game")]
mod parity_library_versions;
#[cfg(feature = "game")]
mod parity_logs;
#[cfg(feature = "game")]
mod parity_mail;
#[cfg(feature = "game")]
mod parity_metaxploit;
#[cfg(feature = "game")]
mod parity_missions;
#[cfg(feature = "game")]
mod parity_network;
#[cfg(feature = "game")]
mod parity_npc_mail;
#[cfg(feature = "game")]
mod parity_npcs;
#[cfg(feature = "game")]
mod parity_objects;
#[cfg(feature = "game")]
mod parity_payment_schedule;
#[cfg(feature = "game")]
mod parity_programs;
#[cfg(feature = "game")]
mod parity_random_content;
#[cfg(feature = "game")]
mod parity_restart;
#[cfg(feature = "game")]
mod parity_services;
#[cfg(feature = "game")]
mod parity_traces;
#[cfg(feature = "game")]
mod parity_traffic_edges;
#[cfg(feature = "game")]
mod parity_zero_day_rumor;
mod support;
