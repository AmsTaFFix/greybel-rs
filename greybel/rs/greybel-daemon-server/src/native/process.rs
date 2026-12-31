use std::io;
use std::path::{Path, PathBuf};

use duplex_provider_driver_worker::process::{Command, Exit, PreparedProcess, Process, StderrMode};
use futures_channel::mpsc;
use futures_util::future::LocalBoxFuture;
use tokio::sync::oneshot;

use super::block::ProgramBlock;
use super::driver::{NativeDriver, NativeTransport};
use crate::{ProgramEnd, ProgramInstance, TASK_VARIABLE};

pub(super) struct ProgramProcess;

impl ProgramProcess {
    pub(super) fn start(
        program: &Path,
        arguments: &[String],
        folder: Option<&Path>,
        task: u64,
    ) -> io::Result<ProgramInstance<NativeDriver>> {
        let (lines, log) = mpsc::unbounded();
        let mut command = Command::new(program)
            .add_args(arguments)
            .set_env(TASK_VARIABLE, task.to_string())
            .set_stderr(StderrMode::capture_lines(move |line| {
                let _ = lines.unbounded_send(line.to_owned());
            }))
            .kill_tree(true)
            .hide_window(true);

        if let Some(folder) = folder {
            command = command.set_current_dir(folder);
        }

        let process = command.prepare(NativeTransport::create_roles())?;
        let (kill_sender, kill_request) = oneshot::channel();

        Ok(ProgramInstance {
            pid: process.id(),
            transport: process.transport().clone(),
            log,
            start: Box::new({
                let program = program.to_owned();

                move || Self::start_transport(process, kill_request, program)
            }),
            kill_callback: Box::new(move || {
                let _ = kill_sender.send(());
            }),
        })
    }

    fn start_transport(
        process: PreparedProcess<NativeDriver>,
        kill_request: oneshot::Receiver<()>,
        program: PathBuf,
    ) -> LocalBoxFuture<'static, ProgramEnd> {
        match process.start() {
            Ok(process) => Box::pin(Self::supervise(process, kill_request, program)),
            Err(error) => Box::pin(std::future::ready(ProgramEnd::Failure {
                message: error.to_string(),
            })),
        }
    }

    async fn supervise(
        process: Process<NativeDriver>,
        kill_request: oneshot::Receiver<()>,
        program: PathBuf,
    ) -> ProgramEnd {
        let exit = tokio::select! {
            exit = process.wait() => exit,
            Ok(()) = kill_request => process.kill().await,
        };

        match exit {
            Ok(Exit {
                status: Some(status),
                is_kill: false,
                run_time,
            }) => match ProgramBlock::from_exit(&program, status, run_time) {
                Some(block) => ProgramEnd::Failure {
                    message: block.to_string(),
                },
                None => ProgramEnd::Exit {
                    code: status.code(),
                },
            },
            Ok(exit) => ProgramEnd::Exit {
                code: exit.status.and_then(|status| status.code()),
            },
            Err(error) => ProgramEnd::Failure {
                message: error.to_string(),
            },
        }
    }
}
