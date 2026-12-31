#![expect(
    clippy::too_many_lines,
    reason = "Integration tests read top to bottom"
)]

mod admin_computer;
mod admin_network;
mod apt_repository;
mod bank_payments;
mod ctf;
mod ctf_score;
mod debug;
mod debug_zero_day;
mod economy;
mod exploit_shop;
mod filesystem;
mod fixtures;
mod global_methods;
mod guilds;
mod interpreter;
mod libraries;
mod library_versions;
mod mail;
mod npcs;
mod objects;
mod processes;
mod regex_engine;
mod router_ports;
mod rshell;
mod safe_mode;
mod saved_networks;
mod scan;
mod scheduler;
mod script_gui;
mod semantics;
mod services;
mod smart;
mod sniffer;
mod support;
mod switch;
mod system_log;
mod terminal;
mod throttle;
mod traces;
mod traffic;
mod zero_day_rumor;
