use std::time::Duration;

use crate::{Command, SceneModel, TransactionResult, TransactionStatus};

/// The message hook has the same transaction state machine.
#[derive(Debug, Default)]
pub struct TransactionBuffer {
    open: Option<OpenTransaction>,
}

#[derive(Debug)]
struct OpenTransaction {
    transaction: u32,
    start: Duration,
    commands: Vec<Command>,
    arrival_count: u32,
    memory: usize,
    is_over_limit: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransactionStep {
    Execute(Command),
    Collect,
    /// Executes commands in order within one update and appends their failures to the result.
    Apply {
        commands: Vec<Command>,
        result: TransactionResult,
    },
    Report(TransactionResult),
}

impl TransactionBuffer {
    pub const TIME_LIMIT: Duration = Duration::from_secs(30);

    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn expire(&mut self, now: Duration) -> Option<TransactionResult> {
        self.open
            .take_if(|open| now.saturating_sub(open.start) >= Self::TIME_LIMIT)
            .map(|open| open.end(TransactionStatus::Abandonment))
    }

    pub fn receive(
        &mut self,
        command: Command,
        now: Duration,
        scene_memory: usize,
    ) -> TransactionStep {
        match command {
            Command::Begin { transaction }
                if self
                    .open
                    .as_ref()
                    .is_some_and(|open| open.transaction == transaction) =>
            {
                TransactionStep::Collect
            }
            Command::Begin { transaction } => self
                .open
                .replace(OpenTransaction::new(transaction, now))
                .map_or(TransactionStep::Collect, |previous| {
                    TransactionStep::Report(previous.end(TransactionStatus::Abandonment))
                }),
            Command::Commit {
                transaction,
                command_count,
            } => match self.open.take_if(|open| open.transaction == transaction) {
                Some(open) if open.is_over_limit => {
                    TransactionStep::Report(open.end(TransactionStatus::OverLimit))
                }
                Some(open) if open.arrival_count == command_count => TransactionStep::Apply {
                    result: TransactionResult {
                        transaction,
                        status: TransactionStatus::Success,
                        arrival_count: open.arrival_count,
                        failures: Vec::new(),
                    },
                    commands: open.commands,
                },
                Some(open) => TransactionStep::Report(open.end(TransactionStatus::Incomplete)),
                None => TransactionStep::Report(TransactionResult {
                    transaction,
                    status: TransactionStatus::Incomplete,
                    arrival_count: 0,
                    failures: Vec::new(),
                }),
            },
            command if !command.affects_scene() => TransactionStep::Execute(command),
            command => match &mut self.open {
                Some(open) => {
                    open.add(command, scene_memory);

                    TransactionStep::Collect
                }
                None => TransactionStep::Execute(command),
            },
        }
    }

    pub fn clear(&mut self) {
        self.open = None;
    }
}

impl OpenTransaction {
    const fn new(transaction: u32, start: Duration) -> Self {
        Self {
            transaction,
            start,
            commands: Vec::new(),
            arrival_count: 0,
            memory: 0,
            is_over_limit: false,
        }
    }

    fn add(&mut self, command: Command, scene_memory: usize) {
        self.arrival_count = self.arrival_count.saturating_add(1);

        if self.is_over_limit {
            return;
        }

        self.memory += command.memory();

        if scene_memory + self.memory > SceneModel::MEMORY_LIMIT {
            self.is_over_limit = true;
            self.commands = Vec::new();
            self.memory = 0;

            return;
        }

        self.commands.push(command);
    }

    fn end(self, status: TransactionStatus) -> TransactionResult {
        TransactionResult {
            transaction: self.transaction,
            status,
            arrival_count: self.arrival_count,
            failures: Vec::new(),
        }
    }
}
