use crate::base::refusal::{Refusal, RuleResult};
use crate::computer::ssh::SSH_SCRIPT_PARAM;
use crate::path;

define_enum! {
    pub enum DeviceKind {
        Computer = 0,
        Router = 1,
        Switch = 2,
        Hub = 3,
        Camera = 4,
        Microwave = 5,
        Fridge = 6,
        Smartphone = 7,
    }
}

pub const SYSTEM_PROCESSES: [(u32, &str, f32); 2] = [(1, "kernel_task", 64.0), (2, "Xorg", 128.0)];

#[must_use]
pub fn is_system_process(name: &str) -> bool {
    SYSTEM_PROCESSES
        .iter()
        .any(|(_, system, _)| *system == name)
}

pub const CLOCK_PROGRAM_PATH: &str = "/usr/bin/Clock.exe";
pub const CLOCK_PROGRAM_NAME: &str = "Clock.exe";

pub const SESSION_PROCESS: &str = "dsession";

#[must_use]
pub fn derive_session_pid(surname: &str) -> u32 {
    let mut random = mono_random::Random::new(mono_string::hash_code(surname));

    12_000 + u32::try_from(random.next_below(8_000)).expect("below 8000")
}

pub const REBOOT_MINUTES: u64 = 3;
pub const FLOOD_REBOOT_MINUTES: u64 = 20;

#[must_use]
pub const fn calculate_reboot_seconds(is_flood_reboot: bool) -> u64 {
    let minutes = if is_flood_reboot {
        FLOOD_REBOOT_MINUTES
    } else {
        REBOOT_MINUTES
    };

    minutes * crate::SECONDS_PER_MINUTE
}

pub const MAX_USERS: usize = 16;
pub const FIRST_SPAWN_PID: u32 = 1000;
pub const PROCESS_RAM_MB: f32 = 25.0;
pub const SAFE_MODE_TERMINAL: &str = "Terminal-safemode";
pub const SAFE_MODE_TERMINAL_RAM_MB: f32 = 0.1;

/// Mono does not round the product and quotient separately before formatting.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "C# casts total RAM to float inside the unrounded percentage expression"
)]
pub fn calculate_process_memory_percent(ram_used_mb: f32, total_ram_mb: u32) -> f64 {
    f64::from(ram_used_mb) * f64::from(100.0_f32) / f64::from(total_ram_mb as f32)
}

pub const MAX_TERMINALS: usize = 15;
pub const MAX_LAUNCH_DEPTH: u32 = 32;
pub const PROTECTED_PIDS: i32 = 12_000;
pub const MAX_PROCESS_NAME: usize = 24;
/// Entries are not lowercased, so `Xorg` is allowed, matching the game.
pub const RESERVED_PROCESS_NAMES: &[&str] =
    &[SESSION_PROCESS, "kernel_task", "Xorg", SSH_SCRIPT_PARAM];

/// The game reports a 28-character limit but enforces 24.
pub fn check_process_name(name: &str) -> RuleResult {
    if !path::is_valid_name(name) {
        Err(Refusal::InvalidProcessName)
    } else if name.chars().count() > MAX_PROCESS_NAME {
        Err(Refusal::ProcessNameTooLong)
    } else if RESERVED_PROCESS_NAMES.contains(&name.to_lowercase().trim()) {
        Err(Refusal::ReservedProcessName(name.to_owned()))
    } else {
        Ok(())
    }
}
