use greyhack_behaviour::{PROTECTED_PIDS, ROOT_USER, calculate_process_memory_percent};

use crate::systems::ProcessService;
use crate::systems::computer::failure::ComputerFailure;
use crate::{ComputerId, Result};

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessUsage {
    pub user: String,
    pub pid: u32,
    pub cpu: f32,
    pub memory: f64,
    pub name: String,
}

/// Grey Hack `ComputerIntrinsics.close_program`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessClose {
    NoComputer,
    NoProcess,
    Success,
    /// A terminal command closing its own process stops the caller.
    OwnProcess,
    Refusal(ComputerFailure),
}

impl ProcessService {
    /// NPC user processes are intentionally omitted (`ComputerIntrinsics.show_procs`).
    pub async fn list_process_usage(
        &self,
        computer: ComputerId,
    ) -> Result<Option<Vec<ProcessUsage>>> {
        if self.computer_rows.find_computer(computer).await?.is_none() {
            return Ok(None);
        }

        let ram = self.hardware_rows.read_hardware(computer).await?.ram_mb();

        Ok(Some(
            self.build_process_table(computer)
                .await?
                .into_iter()
                .map(|process| ProcessUsage {
                    user: process.user,
                    pid: process.pid,
                    cpu: process.cpu,
                    memory: calculate_process_memory_percent(process.ram_mb, ram),
                    name: process.name,
                })
                .collect(),
        ))
    }

    /// Grey Hack `ComputerIntrinsics.close_program`; `terminal_command` closes the caller instead.
    pub async fn close_process(
        &self,
        computer: ComputerId,
        user: &str,
        pid: i32,
        script_process: Option<(ComputerId, u32)>,
        terminal_command: Option<(ComputerId, u32)>,
    ) -> Result<ProcessClose> {
        if self.computer_rows.find_computer(computer).await?.is_none() {
            return Ok(ProcessClose::NoProcess);
        }

        if pid >= PROTECTED_PIDS {
            return Ok(ProcessClose::Refusal(ComputerFailure::SystemProcess));
        }

        let Some(process) = (match u32::try_from(pid) {
            Ok(pid) => self.find_process(computer, pid).await?,
            Err(_) => None,
        }) else {
            return Ok(ProcessClose::NoProcess);
        };

        if user != ROOT_USER && process.user != user {
            return Ok(ProcessClose::Refusal(ComputerFailure::ForeignProcess {
                pid,
                user: process.user,
            }));
        }

        if process.system {
            return Ok(ProcessClose::Refusal(ComputerFailure::SystemProcess));
        }

        let target = Some((computer, process.pid));

        // Player scripts cannot close their terminal's program (`GreyInterpreter.PID`).
        if self.world.is_player(computer) && script_process == target {
            return Ok(ProcessClose::Refusal(ComputerFailure::ScriptProcess));
        }

        // Self-close stops the caller; the runtime removes the process (`HelperScript.subPID`).
        if terminal_command == target {
            return Ok(ProcessClose::OwnProcess);
        }

        self.end_process(computer, process.pid).await?;

        if let Some(service) = process.service {
            self.stop_service(computer, service).await?;
        }

        Ok(ProcessClose::Success)
    }
}
