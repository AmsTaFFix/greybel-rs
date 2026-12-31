use greybel_source_map::SourceMap;
use greyhack_behaviour::{
    BASH_PATH, FileKind, MAX_TERMINALS, PROCESS_RAM_MB, SAFE_MODE_TERMINAL, SESSION_PROCESS,
    ServiceId, derive_session_pid,
};
use greyhack_world_assets::Script;

use crate::systems::ProcessService;
use crate::{ComputerId, Process, ProcessFailure, Result};

impl ProcessService {
    #[expect(
        clippy::cast_precision_loss,
        reason = "ShellIntrinsics.launch and Computer.AddProcess compare RAM with C# floats"
    )]
    pub async fn check_process_capacity(
        &self,
        computer: ComputerId,
        additional_ram: f32,
        is_terminal: bool,
    ) -> Result<Result<(), ProcessFailure>> {
        let Some(row) = self.computer_rows.find_computer(computer).await? else {
            return Ok(Err(ProcessFailure::ComputerUnavailable));
        };
        let processes = self.computer_rows.list_processes(computer).await?;

        if is_terminal
            && processes
                .iter()
                .filter(|process| process.is_terminal)
                .count()
                >= MAX_TERMINALS
        {
            return Ok(Err(ProcessFailure::TooManyTerminals));
        }

        let ram_usage: f32 = processes.iter().map(|process| process.ram_mb).sum();

        if ram_usage + additional_ram
            > self.hardware_rows.read_hardware(row.id).await?.ram_mb() as f32
        {
            return Ok(Err(ProcessFailure::NoRam {
                remote: !self.world.is_player(computer),
            }));
        }

        Ok(Ok(()))
    }

    pub async fn list_processes(&self, computer: ComputerId) -> Result<Vec<Process>> {
        self.computer_rows.list_processes(computer).await
    }

    /// One `dsession` per login first, then processes by PID (`show_procs`).
    pub async fn build_process_table(&self, computer: ComputerId) -> Result<Vec<Process>> {
        let mut users: Vec<String> = Vec::new();

        for user in self.computer_rows.list_sessions(computer).await? {
            if !users.contains(&user) {
                users.push(user);
            }
        }

        let mut table = Vec::with_capacity(users.len());

        for user in users {
            let surname = match self
                .user_rows
                .find_user(computer, &user)
                .await?
                .and_then(|user| user.person)
            {
                Some(person) => self
                    .person_rows
                    .find_person(person)
                    .await?
                    .map(|person| person.surname),
                None => None,
            };

            table.push(Process {
                pid: derive_session_pid(&surname.unwrap_or_default()),
                user,
                name: SESSION_PROCESS.to_owned(),
                cpu: 0.0,
                ram_mb: PROCESS_RAM_MB,
                system: false,
                service: None,
                is_terminal: false,
            });
        }

        table.extend(self.computer_rows.list_processes(computer).await?);

        Ok(table)
    }

    /// The safe-mode terminal means the desktop is not running (`PlayerHelperServer.CheckIniErrorServerRpc`).
    pub async fn is_in_safe_mode(&self, computer: ComputerId) -> Result<bool> {
        Ok(self
            .computer_rows
            .list_processes(computer)
            .await?
            .iter()
            .any(|process| {
                process.system && process.is_terminal && process.name == SAFE_MODE_TERMINAL
            }))
    }

    pub async fn find_process(&self, computer: ComputerId, pid: u32) -> Result<Option<Process>> {
        self.computer_rows.find_process(computer, pid).await
    }

    pub async fn spawn_process(
        &self,
        computer: ComputerId,
        user: &str,
        command: &str,
        service: Option<ServiceId>,
    ) -> Result<u32> {
        self.computer_rows
            .spawn_process(computer, user, command, service, false)
            .await
    }

    pub async fn spawn_terminal(
        &self,
        computer: ComputerId,
        user: &str,
        command: &str,
    ) -> Result<u32> {
        self.computer_rows
            .spawn_process(computer, user, command, None, true)
            .await
    }

    /// Falls back to the built-in bash (`Computer.GetExecutableBash`).
    pub async fn find_bash_program(
        &self,
        computer: ComputerId,
        user: &str,
    ) -> Result<(String, SourceMap)> {
        let account = self.users.find_user(computer, user).await?;
        let program = match self.lookup.find_file(computer, BASH_PATH, true).await? {
            Some(node)
                if self
                    .permissions
                    .has_node_permission(
                        &node,
                        greyhack_behaviour::Permission::Execute,
                        account.as_ref(),
                    )
                    .await? =>
            {
                node.data()
                    .filter(|data| data.kind == FileKind::Program && !data.content.is_empty())
                    .map(|data| (data.content.clone(), data.source_map.clone()))
            }
            _ => None,
        };

        Ok(program.unwrap_or_else(|| {
            let bash = Script::find("bash").expect("the game ships its bash");

            (bash.source.to_owned(), SourceMap::default())
        }))
    }

    pub async fn end_process(&self, computer: ComputerId, pid: u32) -> Result<bool> {
        self.world.world_mut().process_ends.insert(computer);

        self.computer_rows.end_process(computer, pid).await
    }
}
