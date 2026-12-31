use std::collections::HashMap;
use std::rc::Rc;

use greyhack_world_core::ComputerId;
use greyhack_world_programs::protocol::{
    ClientEnd, EndReason, ObjectId, ProgramEnd, ProgramId, ScriptFailure,
};
use greyhack_world_programs::{
    Process, ProgramEnd as TreeProgramEnd, ProgramTree, TerminalConnection, TreeId,
};

use super::{ConnectionChannel, ServerState, ServerWorld};
use crate::{OperationError, Result, connection};

pub(crate) struct Termination {
    pub(crate) program: ProgramId,
    pub(crate) reason: EndReason,
    pub(crate) process: Option<Process<ComputerId>>,
    pub(crate) connection: u32,
    pub(crate) channel: ConnectionChannel,
}

impl ServerState {
    pub(super) async fn terminate_ended_programs(
        &self,
        state: &mut ServerWorld,
        reboots: &[ComputerId],
    ) {
        let computers = state.world.take_changed_computers();
        let processes = state.trees.processes_by_computers(&computers);
        let mut programs_by_tree: HashMap<TreeId, Vec<(ProgramId, EndReason)>> = HashMap::new();

        for (key, program, (computer, pid)) in processes {
            let process = match state
                .world
                .modules
                .core
                .computers
                .processes
                .find_process(computer, pid)
                .await
            {
                Ok(process) => process,
                Err(error) => {
                    self.record_failure(error);

                    return;
                }
            };

            match state
                .world
                .modules
                .core
                .networks
                .topology
                .find_computer(computer)
                .await
            {
                Ok(Some(_)) if process.is_some() => {}
                Ok(Some(_)) if reboots.contains(&computer) => {
                    programs_by_tree
                        .entry(key)
                        .or_default()
                        .push((program, EndReason::Reboot));
                }
                Ok(Some(_)) => {
                    programs_by_tree
                        .entry(key)
                        .or_default()
                        .push((program, EndReason::Closed));
                }
                Ok(None) => {
                    programs_by_tree
                        .entry(key)
                        .or_default()
                        .push((program, EndReason::ComputerRemoval));
                }
                Err(error) => {
                    self.record_failure(error);

                    return;
                }
            }
        }

        if programs_by_tree.is_empty() {
            return;
        }

        let mut terminations = Vec::new();

        for (key, programs_by_tree) in programs_by_tree {
            let program_ends = state
                .tree_mut(key)
                .expect("the scanned tree exists")
                .take_terminations(&programs_by_tree);

            terminations.extend(self.with_channels(key, program_ends));
        }

        self.end_terminations(state, terminations).await;
    }

    fn with_channels(
        &self,
        key: TreeId,
        program_ends: Vec<TreeProgramEnd<ComputerId>>,
    ) -> Vec<Termination> {
        program_ends
            .into_iter()
            .filter_map(|program_end| {
                Some(Termination {
                    program: program_end.program,
                    reason: program_end.reason,
                    process: program_end.process,
                    connection: self.trees.get(key)?.connection(),
                    channel: self
                        .index
                        .borrow()
                        .channel(key, self.trees.get(key)?.connection())?,
                })
            })
            .collect()
    }

    pub(super) async fn end_terminations(
        &self,
        state: &mut ServerWorld,
        terminations: Vec<Termination>,
    ) {
        for termination in &terminations {
            if let Err(error) = self
                .cancel_jobs(state, |job| {
                    job.connection == termination.connection && job.program == termination.program
                })
                .await
            {
                self.record_failure(error);
            }

            if let Err(error) = state
                .world
                .modules
                .shell
                .shells
                .end_program_effects(termination.process, u64::from(termination.program.id))
                .await
            {
                self.record_failure(error);
            }
        }

        self.program_ends
            .borrow_mut()
            .extend(terminations.into_iter().map(|termination| {
                (
                    ProgramEnd {
                        program: termination.program,
                        reason: termination.reason,
                    },
                    termination.channel,
                )
            }));
    }

    pub(crate) async fn end_program(
        &self,
        state: &mut ServerWorld,
        connection: u32,
        program: ProgramId,
        reason: ClientEnd,
    ) {
        let key = self.trees.tree_by_program(program);

        if reason == ClientEnd::Exited
            && let Some(key) = key
            && let Err(error) = self.close_terminal(state, key, program).await
        {
            self.record_failure(error);
        }

        let Some(key) = key else {
            return;
        };
        let Some(program_end) = state
            .tree_mut(key)
            .expect("the indexed tree exists")
            .pop(program)
        else {
            return;
        };

        if let Err(error) = self
            .cancel_jobs(state, |job| {
                job.connection == connection && job.program == program
            })
            .await
        {
            self.record_failure(error);
        }

        if let Err(error) = state
            .world
            .modules
            .shell
            .shells
            .end_program_effects(program_end.process, u64::from(program.id))
            .await
        {
            self.record_failure(error);
        }

        let children = self.with_channels(key, program_end.children);

        self.end_terminations(state, children).await;
    }

    pub(super) async fn close_terminal(
        &self,
        state: &mut ServerWorld,
        key: TreeId,
        program: ProgramId,
    ) -> greyhack_world_core::Result<()> {
        let Some((host, root)) = state
            .tree(key)
            .map(|tree| (tree.terminal_host(program), tree.root_process()))
        else {
            return Ok(());
        };
        let (Some(host), Some((root_computer, root_pid))) = (host, root) else {
            return Ok(());
        };

        if !state
            .world
            .modules
            .shell
            .shells
            .is_terminal_active(host, (root_computer, root_pid))
            .await?
        {
            return Ok(());
        }

        let player = state.world.handle.player();
        let terminal_connection = state
            .tree_mut(key)
            .expect("the indexed tree exists")
            .exit_terminal(program, player);
        let Some(TerminalConnection { source, remote }) = terminal_connection else {
            return Ok(());
        };

        state
            .world
            .modules
            .shell
            .shells
            .log_terminal_exit(source, remote)
            .await
    }

    pub(crate) async fn close_lost_terminal<T>(
        &self,
        state: &mut ServerWorld,
        _connection: u32,
        program: ProgramId,
        result: &Result<T>,
        has_reboot: bool,
    ) {
        let has_interruption = matches!(
            result,
            Err(OperationError::Script(ScriptFailure::ConnectionInterrupted))
        );

        if !has_interruption && !has_reboot {
            return;
        }

        let Some(key) = self.trees.tree_by_program(program) else {
            return;
        };
        let Some(terminal) = state
            .tree(key)
            .and_then(|tree| tree.enclosing_terminal(program))
        else {
            return;
        };

        if let Err(error) = self.close_terminal(state, key, terminal).await {
            self.record_failure(error);
        }

        if has_reboot {
            let program_ends = {
                let mut tree = state.tree_mut(key).expect("the indexed tree exists");
                let mut reboot_requests = vec![(terminal, EndReason::Reboot)];

                reboot_requests.extend(
                    tree.terminal_launcher(terminal)
                        .map(|launcher| (launcher, EndReason::Reboot)),
                );

                tree.take_terminations(&reboot_requests)
            };
            let terminations = self.with_channels(key, program_ends);

            self.end_terminations(state, terminations).await;
        }
    }

    pub(super) fn send_program_ends(&self) {
        let program_ends = std::mem::take(&mut *self.program_ends.borrow_mut());

        for (program_end, channel) in program_ends {
            let _ = channel.send_program_end(&program_end);
        }
    }

    pub(crate) fn add_root(
        &self,
        state: &mut ServerWorld,
        connection: u32,
        process: Option<Process<ComputerId>>,
        session: ObjectId,
        safe_terminal: bool,
    ) -> Result<ProgramId> {
        let (program, _key) = self
            .index
            .borrow_mut()
            .add_program(connection)
            .ok_or(OperationError::Script(ScriptFailure::ProgramEnded))?;

        state.trees.insert(ProgramTree::new(
            connection,
            program,
            process,
            session,
            safe_terminal,
        ));

        Ok(program)
    }

    pub(crate) fn has_programs(&self, connection: u32) -> bool {
        self.trees.has_programs(connection)
    }

    pub(super) fn end_connection(self: &Rc<Self>, connection: u32, spawn: &connection::Spawner) {
        let channel = self.index.borrow_mut().remove_connection(connection);

        self.budgets
            .remove(&self.trees.trees_by_connection(connection));

        drop(channel);

        let state = Rc::clone(self);

        spawn(Box::pin(async move {
            state
                .cycle(
                    async |world_state| {
                        let processes = world_state.trees.remove_connection(connection);

                        if let Err(error) = state
                            .cancel_jobs(world_state, |job| job.connection == connection)
                            .await
                        {
                            state.record_failure(error);
                        }

                        if let Err(error) = world_state
                            .world
                            .modules
                            .shell
                            .shells
                            .end_orphaned_processes(&processes)
                            .await
                        {
                            state.record_failure(error);
                        }
                    },
                    true,
                )
                .await;
        }));
    }
}
