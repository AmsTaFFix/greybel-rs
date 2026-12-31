use greybel_source_map::SourceMap;
use greyhack_behaviour::{
    FileKind, MAX_LAUNCH_DEPTH, PROCESS_RAM_MB, Permission, find_forbidden_param_token, path,
};
use greyhack_world_core::{ComputerId, ProcessFailure, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchFailure {
    NoCommand(String),
    NotExecutable(String),
    NotScript(String),
    NoPermission,
    GuiUnavailable,
    InvalidParameter(String),
    StackCallLimit,
    Process(ProcessFailure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchedProgram {
    pub process: (ComputerId, u32),
    pub path: String,
    pub source: String,
    pub source_map: SourceMap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Launch {
    Missing,
    Refusal(LaunchFailure),
    Program(LaunchedProgram),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalFailure {
    ComputerUnavailable,
    StackCallLimit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalProgram {
    pub source: String,
    pub source_map: SourceMap,
}

impl LaunchService {
    pub async fn launch_program(
        &self,
        computer: ComputerId,
        user: &str,
        path: &str,
        params: &[String],
        depth: u32,
        safe_terminal: bool,
    ) -> Result<Launch> {
        if self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .is_none()
        {
            return Ok(Launch::Missing);
        }

        let refusal = |failure| Ok(Launch::Refusal(failure));
        let Some(node) = self.files.lookup.find_file(computer, path, true).await? else {
            return refusal(LaunchFailure::NoCommand(path.to_owned()));
        };
        let Some(data) = node.data().filter(|data| data.is_executable()) else {
            return refusal(LaunchFailure::NotExecutable(node.name().to_owned()));
        };
        let account = self.computers.users.find_user(computer, user).await?;
        let safe_permissions = safe_terminal && computer == self.world.player();

        if !self
            .files
            .permissions
            .can_access(&node, account.as_ref())
            .await?
            || (!safe_permissions
                && !self
                    .files
                    .permissions
                    .has_node_permission(&node, Permission::Execute, account.as_ref())
                    .await?)
        {
            return refusal(LaunchFailure::NoPermission);
        }

        if safe_terminal && data.command_name.contains(".exe") {
            return refusal(LaunchFailure::GuiUnavailable);
        }

        if data.kind != FileKind::Program && !data.command_name.contains(".exe") {
            return refusal(LaunchFailure::NotScript(data.command_name.clone()));
        }

        let name = if data.command_name.is_empty() {
            node.name().to_owned()
        } else {
            data.command_name.replace(".exe", "")
        };
        let (source, source_map) = (data.content.clone(), data.source_map.clone());

        if let Some(token) = params
            .iter()
            .find_map(|param| find_forbidden_param_token(param))
        {
            return refusal(LaunchFailure::InvalidParameter(token.to_owned()));
        }

        if depth > MAX_LAUNCH_DEPTH {
            return refusal(LaunchFailure::StackCallLimit);
        }

        if let Err(failure) = self
            .computers
            .processes
            .check_process_capacity(computer, PROCESS_RAM_MB, false)
            .await?
        {
            return refusal(LaunchFailure::Process(failure));
        }

        let pid = self
            .computers
            .processes
            .spawn_process(computer, user, &name, None)
            .await?;

        Ok(Launch::Program(LaunchedProgram {
            process: (computer, pid),
            path: format!("{}/{name}", path::parent(path)),
            source,
            source_map,
        }))
    }

    pub async fn load_terminal_program(
        &self,
        computer: ComputerId,
        user: &str,
        depth: u32,
    ) -> Result<std::result::Result<TerminalProgram, TerminalFailure>> {
        if self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .is_none()
        {
            return Ok(Err(TerminalFailure::ComputerUnavailable));
        }

        if depth > MAX_LAUNCH_DEPTH {
            return Ok(Err(TerminalFailure::StackCallLimit));
        }

        let (source, source_map) = self
            .computers
            .processes
            .find_bash_program(computer, user)
            .await?;

        Ok(Ok(TerminalProgram { source, source_map }))
    }
}

pub struct LaunchService {
    pub(crate) world: greyhack_world_core::WorldRef,
    pub(crate) computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
    pub(crate) files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
    pub(crate) networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
}

impl LaunchService {
    pub(crate) fn new(
        world: &greyhack_world_core::WorldRef,
        computers: greyhack_world_modules::Dep<greyhack_world_core::ComputerService>,
        files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
        networks: greyhack_world_modules::Dep<greyhack_world_core::NetworkService>,
    ) -> Self {
        Self {
            world: world.clone(),
            computers,
            files,
            networks,
        }
    }
}
