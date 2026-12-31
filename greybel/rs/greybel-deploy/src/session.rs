use std::collections::VecDeque;
use std::fmt::Write as _;

use greybel_bundler::AssetBundle;
use md5::{Digest, Md5};

use crate::line::{CommandBuffer, DeployLine, LineError};
use crate::plan::DeployPlan;
use crate::report::DeployReport;
use crate::schema::{AssetHash, Command, Response};
use crate::script::DeployScript;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DeployError {
    #[error(transparent)]
    Line(#[from] LineError),
    #[error(
        "the deploy script sent {response_count} responses to a batch of {command_count} commands"
    )]
    ResponseCount {
        command_count: usize,
        response_count: usize,
    },
    #[error("{action} failed: {message}")]
    Command { action: String, message: String },
    #[error("the deploy session is over")]
    End,
    #[error("the deploy script stopped before its end")]
    Interruption,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Start,
    Write,
    Close,
    End,
}

#[derive(Debug)]
pub struct DeploySession {
    plan: DeployPlan,
    stage: Stage,
    batches: VecDeque<Vec<CommandBuffer>>,
    parts: VecDeque<String>,
    batch: Vec<Command>,
    report: DeployReport,
    failure: Option<DeployError>,
}

impl DeploySession {
    #[must_use]
    pub fn new(plan: DeployPlan) -> Self {
        Self {
            plan,
            stage: Stage::Start,
            batches: VecDeque::new(),
            parts: VecDeque::new(),
            batch: Vec::new(),
            report: DeployReport::default(),
            failure: None,
        }
    }

    #[must_use]
    pub fn arguments(&self) -> Vec<String> {
        let record_name = self.plan.assets.as_ref().map(AssetBundle::record_name);

        DeployScript::create_arguments(
            self.plan.temporary_folder.as_deref(),
            record_name.as_deref(),
        )
    }

    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.stage == Stage::End
    }

    pub fn respond(&mut self, prompt: &str) -> Result<String, DeployError> {
        match self.stage {
            Stage::End => Err(DeployError::End),
            Stage::Start => {
                self.stage = Stage::Write;
                self.queue_start();

                Ok(self.send_batch())
            }
            Stage::Write | Stage::Close => Ok(match self.parts.pop_front() {
                Some(part) => part,
                None => self.read_responses(prompt),
            }),
        }
    }

    pub fn into_report(self) -> Result<DeployReport, DeployError> {
        match self.failure {
            Some(failure) => Err(failure),
            None if self.stage == Stage::End => Ok(self.report),
            None => Err(DeployError::Interruption),
        }
    }

    #[must_use]
    pub fn hash(content: &str) -> String {
        Md5::digest(content.as_bytes())
            .iter()
            .fold(String::with_capacity(32), |mut text, byte| {
                let _ = write!(text, "{byte:02x}");

                text
            })
    }

    fn queue_start(&mut self) {
        let Some(assets) = self
            .plan
            .assets
            .as_ref()
            .filter(|assets| !assets.files.is_empty())
        else {
            self.queue_writes(&[]);

            return;
        };
        let command = Command::Check {
            folder: assets.ingame_folder.clone(),
            files: assets
                .files
                .iter()
                .map(|file| AssetHash {
                    path: file.path.clone(),
                    md5: Self::hash(&file.content),
                })
                .collect(),
        };

        // Writes depend on the asset check's response.
        self.batches.push_back(vec![CommandBuffer::new(command)]);
    }

    fn read_responses(&mut self, prompt: &str) -> String {
        let batch = std::mem::take(&mut self.batch);
        let responses = match DeployLine::read::<Response>(prompt) {
            Ok(responses) if responses.len() == batch.len() => responses,
            Ok(responses) => {
                let failure = match responses.as_slice() {
                    [Response::Failure { message }] => DeployError::Command {
                        action: "Reading the command line".to_owned(),
                        message: message.clone(),
                    },
                    _ => DeployError::ResponseCount {
                        command_count: batch.len(),
                        response_count: responses.len(),
                    },
                };

                return self.close(failure);
            }
            Err(error) => return self.close(error.into()),
        };
        let mut is_complete = false;
        let mut failure = None;

        for (command, response) in batch.iter().zip(responses) {
            match response {
                Response::Check { changes, deletions } => {
                    if let Command::Check { files, .. } = command {
                        self.report.match_count +=
                            Self::count(files.len()).saturating_sub(Self::count(changes.len()));
                    }

                    self.report.deletions.extend(deletions);
                    self.queue_writes(&changes);
                }
                Response::Write => self.report.write_count += 1,
                Response::Compile { path } => self.report.programs.push(path),
                Response::Cleanup | Response::Skip | Response::Plan => {}
                Response::Finish => is_complete = true,
                Response::Failure { message } => {
                    failure = Some(DeployError::Command {
                        action: Self::describe(command),
                        message,
                    });
                }
            }
        }

        if is_complete {
            self.stage = Stage::End;

            return String::new();
        }

        if let Some(failure) = failure {
            return self.close(failure);
        }

        if self.batches.is_empty() {
            self.batches
                .push_back(vec![CommandBuffer::new(Command::Finish {
                    folder: String::new(),
                })]);
        }

        self.send_batch()
    }

    fn queue_writes(&mut self, indexes: &[u32]) {
        let mut commands = Vec::new();
        let folder = match &self.plan.assets {
            Some(assets) => {
                for index in indexes {
                    if let Some(file) = usize::try_from(*index)
                        .ok()
                        .and_then(|index| assets.files.get(index))
                    {
                        commands.push(Command::Write {
                            path: assets.ingame_path(file),
                            content: file.content.clone(),
                            is_temporary: false,
                        });
                    }
                }

                assets.ingame_folder.clone()
            }
            None => String::new(),
        };

        for file in &self.plan.files {
            commands.push(Command::Write {
                path: file.path.clone(),
                content: file.content.clone(),
                is_temporary: file.is_temporary,
            });
        }

        if let Some(compilation) = &self.plan.compilation {
            for entry in &compilation.entries {
                commands.push(Command::Compile {
                    entry: entry.clone(),
                    destination: compilation.destination.clone(),
                    allow_import: compilation.allow_import,
                });
            }
        }

        if self.plan.temporary_folder.is_some() {
            commands.push(Command::Cleanup);
        }

        commands.push(Command::Finish { folder });

        let count = |kind: fn(&Command) -> bool| {
            Self::count(commands.iter().filter(|command| kind(command)).count())
        };
        let write_count = count(|command| matches!(command, Command::Write { .. }));
        let compile_count = count(|command| matches!(command, Command::Compile { .. }));

        commands.insert(
            0,
            Command::Plan {
                write_count,
                compile_count,
            },
        );
        self.batches = Self::pack(commands);
    }

    fn pack(commands: Vec<Command>) -> VecDeque<Vec<CommandBuffer>> {
        let mut batches = VecDeque::new();
        let mut batch: Vec<CommandBuffer> = Vec::new();
        let mut size = 0;

        for command in commands {
            let entry = CommandBuffer::new(command);

            if !batch.is_empty()
                && DeployLine::frame_size(batch.len() + 1) + size + entry.size()
                    > DeployLine::PART_LIMIT
            {
                batches.push_back(std::mem::take(&mut batch));
                size = 0;
            }

            size += entry.size();
            batch.push(entry);
        }

        if !batch.is_empty() {
            batches.push_back(batch);
        }

        batches
    }

    fn send_batch(&mut self) -> String {
        let batch = self
            .batches
            .pop_front()
            .expect("a session sends a batch until Finish");

        self.batch = batch
            .iter()
            .map(|command| command.command.clone())
            .collect();
        self.parts = DeployLine::split(&DeployLine::write(&batch)).into();

        self.parts
            .pop_front()
            .expect("a line has at least one part")
    }

    fn close(&mut self, failure: DeployError) -> String {
        if self.failure.is_none() {
            self.failure = Some(failure);
        }

        let mut commands = Vec::new();

        if self.stage == Stage::Write && self.plan.temporary_folder.is_some() {
            commands.push(Command::Cleanup);
        }

        commands.push(Command::Finish {
            folder: String::new(),
        });
        self.stage = Stage::Close;
        self.batches = Self::pack(commands);

        self.send_batch()
    }

    fn count(length: usize) -> u32 {
        u32::try_from(length).unwrap_or(u32::MAX)
    }

    fn describe(command: &Command) -> String {
        match command {
            Command::Check { folder, .. } => format!("Checking the assets in {folder}"),
            Command::Write {
                path,
                is_temporary: true,
                ..
            } => format!("Writing the temporary file {path}"),
            Command::Write { path, .. } => format!("Writing {path}"),
            Command::Compile { entry, .. } => format!("Compiling {entry}"),
            Command::Cleanup => "Deleting the temporary folder".to_owned(),
            Command::Finish { .. } => "Writing the asset record".to_owned(),
            Command::Plan { .. } => "Reporting the counts of writes and compilations".to_owned(),
        }
    }
}
