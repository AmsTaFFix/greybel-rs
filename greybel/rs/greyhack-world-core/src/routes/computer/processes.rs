use greyhack_world_programs::protocol::{Outcome, ProcessUsage, ProgramClose};

use crate::objects::Access;
use crate::routes::Result;
use crate::routes::conversions::IntoProtocol as _;
use crate::{ComputerId, ProcessClose};

/// NPC user processes are omitted.
pub async fn show_procs(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    access: &Access,
) -> Result<Option<Vec<ProcessUsage>>> {
    Ok(world
        .module::<crate::CoreModule>()
        .computers
        .processes
        .list_process_usage(access.computer)
        .await?
        .map(|processes| {
            processes
                .into_iter()
                .map(|process| ProcessUsage {
                    user: process.user,
                    pid: process.pid,
                    cpu: process.cpu,
                    memory: process.memory,
                    name: process.name,
                })
                .collect()
        }))
}

/// Closing the terminal's running command stops the caller instead.
pub async fn close_program(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    access: &Access,
    pid: i32,
    script_process: Option<(ComputerId, u32)>,
    terminal_command: Option<(ComputerId, u32)>,
) -> Result<ProgramClose> {
    Ok(
        match world
            .module::<crate::CoreModule>()
            .computers
            .processes
            .close_process(
                access.computer,
                &access.user,
                pid,
                script_process,
                terminal_command,
            )
            .await?
        {
            ProcessClose::NoComputer => ProgramClose::Outcome(Outcome::Null),
            ProcessClose::NoProcess => ProgramClose::Outcome(Outcome::False),
            ProcessClose::Success => ProgramClose::Outcome(Outcome::True),
            ProcessClose::OwnProcess => ProgramClose::OwnProcess,
            ProcessClose::Refusal(failure) => {
                ProgramClose::Outcome(Outcome::Failure(failure.into_protocol()))
            }
        },
    )
}

/// Requires root or root-group access; safe mode only on the player's computer.
pub async fn reboot(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    access: &Access,
    terminal_computers: &[ComputerId],
    safe_mode: bool,
) -> Result<Outcome> {
    Ok(
        match world
            .module::<crate::CoreModule>()
            .computers
            .processes
            .reboot_as(access.computer, &access.user, terminal_computers, safe_mode)
            .await?
        {
            Ok(true) => Outcome::True,
            Ok(false) => Outcome::Null,
            Err(failure) => Outcome::Failure(failure.into_protocol()),
        },
    )
}
