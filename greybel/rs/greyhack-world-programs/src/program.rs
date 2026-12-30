use crate::protocol::{EndReason, ObjectId, ProgramId};
use crate::state::StateMap;

pub type Process<C> = (C, u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Active,
    Termination,
    Tombstone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalInfo<C> {
    pub host: C,
    pub bounces: u32,
    pub launcher_bounces: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramKind<C> {
    Script,
    Terminal(TerminalInfo<C>),
}

pub struct Program<C> {
    pub id: ProgramId,
    pub process: Option<Process<C>>,
    pub session: ObjectId,
    pub parent: Option<ProgramId>,
    pub depth: u32,
    pub stage: Stage,
    pub kind: ProgramKind<C>,
}

impl<C> Program<C> {
    fn root(id: ProgramId, process: Option<Process<C>>, session: ObjectId) -> Self {
        Self {
            id,
            process,
            session,
            parent: None,
            depth: 0,
            stage: Stage::Active,
            kind: ProgramKind::Script,
        }
    }

    #[must_use]
    pub const fn terminal_info(&self) -> Option<TerminalInfo<C>>
    where
        C: Copy,
    {
        match self.kind {
            ProgramKind::Terminal(info) => Some(info),
            ProgramKind::Script => None,
        }
    }
}

#[derive(Debug)]
pub struct TerminalStack<C> {
    computers: Vec<C>,
}

impl<C> Default for TerminalStack<C> {
    fn default() -> Self {
        Self {
            computers: Vec::new(),
        }
    }
}

impl<C: Copy> TerminalStack<C> {
    pub fn push(&mut self, computer: C) {
        self.computers.push(computer);
    }

    pub fn remove_last(&mut self) {
        self.computers.pop();
    }

    #[must_use]
    pub fn last_shell(&self, player: C) -> C {
        self.computers.last().copied().unwrap_or(player)
    }

    #[must_use]
    pub fn as_slice(&self) -> &[C] {
        &self.computers
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalConnection<C> {
    pub source: C,
    pub remote: C,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProgramEnd<C> {
    pub program: ProgramId,
    pub reason: EndReason,
    pub process: Option<Process<C>>,
}

pub struct ClientProgramEnd<C> {
    pub process: Option<Process<C>>,
    pub children: Vec<ProgramEnd<C>>,
}

#[derive(Debug, Default)]
pub struct RouteEffect {
    pub has_terminal_reboot: bool,
}

pub struct ProgramTree<C> {
    root: ProgramId,
    connection: u32,
    programs: Vec<Program<C>>,
    pub terminals: TerminalStack<C>,
    remote_terminals: Vec<TerminalConnection<C>>,
    safe_terminal: bool,
    states: StateMap,
    effects: RouteEffect,
}

impl<C: Copy + PartialEq> ProgramTree<C> {
    #[must_use]
    pub fn new(
        connection: u32,
        root: ProgramId,
        process: Option<Process<C>>,
        session: ObjectId,
        safe_terminal: bool,
    ) -> Self {
        Self {
            root,
            connection,
            programs: vec![Program::root(root, process, session)],
            terminals: TerminalStack::default(),
            remote_terminals: Vec::new(),
            safe_terminal,
            states: StateMap::default(),
            effects: RouteEffect::default(),
        }
    }

    #[must_use]
    pub const fn connection(&self) -> u32 {
        self.connection
    }

    #[must_use]
    pub const fn root_id(&self) -> ProgramId {
        self.root
    }

    #[must_use]
    pub fn root(&self) -> &Program<C> {
        self.program(self.root)
            .expect("a program tree contains its root")
    }

    #[must_use]
    pub fn current_program(&self) -> Option<&Program<C>> {
        self.programs
            .iter()
            .rev()
            .find(|program| program.stage == Stage::Active)
    }

    #[must_use]
    pub fn program(&self, id: ProgramId) -> Option<&Program<C>> {
        self.programs.iter().find(|program| program.id == id)
    }

    #[must_use]
    pub fn program_mut(&mut self, id: ProgramId) -> Option<&mut Program<C>> {
        self.programs.iter_mut().find(|program| program.id == id)
    }

    #[must_use]
    pub fn active_program(&self, id: ProgramId) -> Option<&Program<C>> {
        self.program(id)
            .filter(|program| program.stage == Stage::Active)
    }

    pub fn push(
        &mut self,
        id: ProgramId,
        process: Option<Process<C>>,
        session: ObjectId,
        parent: ProgramId,
        kind: ProgramKind<C>,
    ) {
        let depth = self.program(parent).map_or(0, |parent| parent.depth + 1);

        self.programs.push(Program {
            id,
            process,
            session,
            parent: Some(parent),
            depth,
            stage: Stage::Active,
            kind,
        });
    }

    #[must_use]
    pub const fn is_safe_terminal(&self) -> bool {
        self.safe_terminal
    }

    pub fn set_safe_terminal(&mut self) {
        self.safe_terminal = true;
    }

    pub fn add_remote_terminal(&mut self, connection: TerminalConnection<C>) {
        self.remote_terminals.push(connection);
    }

    /// Includes `program` itself; innermost first.
    pub fn launcher_sessions(&self, program: ProgramId) -> impl Iterator<Item = ObjectId> + '_ {
        std::iter::successors(self.program(program), |entry| {
            entry.parent.and_then(|parent| self.program(parent))
        })
        .map(|entry| entry.session)
    }

    #[must_use]
    pub fn enclosing_terminal(&self, program: ProgramId) -> Option<ProgramId> {
        let mut id = program;

        loop {
            let entry = self.program(id)?;

            if entry.terminal_info().is_some() {
                return Some(id);
            }

            id = entry.parent?;
        }
    }

    #[must_use]
    pub fn terminal_launcher(&self, terminal: ProgramId) -> Option<ProgramId> {
        self.program(terminal).and_then(|entry| entry.parent)
    }

    #[must_use]
    pub fn terminal_host(&self, program: ProgramId) -> Option<C> {
        self.program(program)
            .and_then(Program::terminal_info)
            .map(|info| info.host)
    }

    #[must_use]
    pub fn last_shell(&self, player: C) -> C {
        self.terminals.last_shell(player)
    }

    /// Grey Hack `HelperScript.CloseRemotePrograms`.
    pub fn exit_terminal(
        &mut self,
        program: ProgramId,
        player: C,
    ) -> Option<TerminalConnection<C>> {
        let info = self.program(program)?.terminal_info()?;

        self.terminals.remove_last();

        let TerminalConnection { source, remote } = self.remote_terminals.pop()?;
        let previous = self
            .remote_terminals
            .last()
            .map_or(player, |connection| connection.remote);

        if remote == previous && info.bounces == info.launcher_bounces {
            return None;
        }

        Some(TerminalConnection {
            source: if source == remote { previous } else { source },
            remote,
        })
    }

    #[must_use]
    pub fn command_process(&self, program: ProgramId) -> Option<Process<C>> {
        let entry = self.active_program(program)?;
        let launcher = self.program(entry.parent?)?;

        matches!(launcher.kind, ProgramKind::Terminal(_))
            .then_some(entry.process)
            .flatten()
    }

    #[must_use]
    pub fn session(&self, program: ProgramId) -> Option<ObjectId> {
        self.active_program(program).map(|entry| entry.session)
    }

    pub fn set_session(&mut self, program: ProgramId, session: ObjectId) {
        if let Some(entry) = self
            .program_mut(program)
            .filter(|entry| entry.stage == Stage::Active)
        {
            entry.session = session;
        }
    }

    pub fn take_launched_process(&mut self, program: ProgramId) -> Option<Process<C>> {
        self.program_mut(program)
            .filter(|entry| entry.stage == Stage::Active && entry.parent.is_some())
            .and_then(|entry| entry.process.take())
    }

    #[must_use]
    pub fn root_process(&self) -> Option<Process<C>> {
        self.root().process
    }

    #[must_use]
    pub fn depth(&self, program: ProgramId) -> u32 {
        self.program(program).map_or(0, |entry| entry.depth)
    }

    #[must_use]
    pub fn has_programs(&self) -> bool {
        self.programs
            .iter()
            .any(|program| program.stage != Stage::Tombstone)
    }

    pub fn pop(&mut self, program: ProgramId) -> Option<ClientProgramEnd<C>> {
        let entry = self.program_mut(program)?;

        if entry.stage == Stage::Tombstone {
            return None;
        }

        let is_active = entry.stage == Stage::Active;

        entry.stage = Stage::Tombstone;

        if !is_active {
            self.acknowledge_children(program.id);

            return Some(ClientProgramEnd {
                process: None,
                children: Vec::new(),
            });
        }

        let process = entry.process;
        let children = self.end_children(&[program.id]);

        Some(ClientProgramEnd { process, children })
    }

    fn acknowledge_children(&mut self, parent: u32) {
        let mut parents = vec![parent];

        while let Some(parent) = parents.pop() {
            for program in &mut self.programs {
                if program.parent == Some(ProgramId { id: parent })
                    && program.stage == Stage::Termination
                {
                    program.stage = Stage::Tombstone;
                    parents.push(program.id.id);
                }
            }
        }
    }

    #[must_use]
    pub fn processes_by_computers(&self, computers: &[C]) -> Vec<(ProgramId, Process<C>)> {
        self.programs
            .iter()
            .filter(|program| program.stage == Stage::Active)
            .filter_map(|program| {
                program
                    .process
                    .filter(|process| computers.contains(&process.0))
                    .map(|process| (program.id, process))
            })
            .collect()
    }

    pub fn take_terminations(&mut self, requests: &[(ProgramId, EndReason)]) -> Vec<ProgramEnd<C>> {
        let mut terminations: Vec<ProgramEnd<C>> = requests
            .iter()
            .filter_map(|&(program, reason)| self.terminate(program, reason))
            .collect();
        let ids: Vec<u32> = terminations
            .iter()
            .map(|termination| termination.program.id)
            .collect();

        terminations.extend(self.end_children(&ids));

        terminations
    }

    fn end_children(&mut self, parents: &[u32]) -> Vec<ProgramEnd<C>> {
        let mut parents = parents.to_vec();
        let mut terminations = Vec::new();
        let mut index = 0;

        while let Some(&parent) = parents.get(index) {
            let children: Vec<u32> = self
                .programs
                .iter()
                .filter(|program| {
                    program.parent == Some(ProgramId { id: parent })
                        && program.stage == Stage::Active
                })
                .map(|child| child.id.id)
                .collect();

            for child in children {
                if let Some(termination) =
                    self.terminate(ProgramId { id: child }, EndReason::ParentEnd)
                {
                    terminations.push(termination);
                    parents.push(child);
                }
            }

            index += 1;
        }

        terminations
    }

    fn terminate(&mut self, id: ProgramId, reason: EndReason) -> Option<ProgramEnd<C>> {
        let program = self
            .program_mut(id)
            .filter(|program| program.stage == Stage::Active)?;

        program.stage = Stage::Termination;

        Some(ProgramEnd {
            program: id,
            reason,
            process: program.process,
        })
    }

    #[must_use]
    pub fn active_processes(&self) -> Vec<Process<C>> {
        self.programs
            .iter()
            .filter(|program| program.stage == Stage::Active)
            .filter_map(|program| program.process)
            .collect()
    }

    pub fn state<T: Default + Send + 'static>(&mut self) -> &T {
        self.states.state::<T>()
    }

    pub fn state_mut<T: Default + Send + 'static>(&mut self) -> &mut T {
        self.states.state_mut::<T>()
    }

    pub fn state_map_mut(&mut self) -> &mut StateMap {
        &mut self.states
    }

    pub fn begin_route(&mut self) {
        self.effects = RouteEffect::default();
    }

    pub fn effects_mut(&mut self) -> &mut RouteEffect {
        &mut self.effects
    }

    pub fn take_effects(&mut self) -> RouteEffect {
        std::mem::take(&mut self.effects)
    }
}
