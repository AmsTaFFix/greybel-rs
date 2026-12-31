use std::cell::RefCell;
use std::pin::pin;
use std::rc::Rc;

use futures_util::future::{Either, select};
use greybel_core::Dialect;
use greybel_documents::AsyncResourceProvider;
use greybel_interpreter::{
    Clock, Interpreter, InterpreterError, InterpreterOptions, PrintOptions, RunResult, Stdout, Vm,
};
use greybel_source_map::SourceMap;
use greyhack_behaviour::path;

use super::child::ChildRunner;
use super::{ServerConnection, register_game};
use crate::Game;
use crate::game::{
    CachedCode, CrashReport, LaunchCache, TerminalOutput, create_launch_key, format_failure,
};
use crate::protocol::{
    ClientEnd, EndProgram, Failure, Outcome, ProgramId, ScriptFailure, ShellWriteBinary,
    StartProgram,
};

#[derive(Debug, thiserror::Error)]
pub enum GreyHackError {
    #[error(transparent)]
    Interpreter(#[from] InterpreterError),
    #[error("the game server is unreachable: {0}")]
    GameServer(#[from] duplex_transport::Error<ScriptFailure>),
    #[error("the program has not started")]
    NoProgram,
    #[error("the game world is not set up")]
    NoGame,
    #[error("{}", write_refusal_text(.0))]
    WriteRefusal(Failure),
    #[error("{0} couldn't be created")]
    FileCreation(String),
    #[error("{0} is a folder")]
    FolderInPlace(String),
    #[error("{0} is a file, not a folder")]
    FileInPlace(String),
}

impl From<duplex_transport::Error> for GreyHackError {
    fn from(error: duplex_transport::Error) -> Self {
        Self::GameServer(error.cast_failure())
    }
}

fn write_refusal_text(failure: &Failure) -> String {
    format_failure("", failure).unwrap_or_else(|error| error.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramBinary {
    pub code: String,
    pub source_map: SourceMap,
}

pub struct GreyHackInterpreter<P> {
    interpreter: Interpreter<P>,
    server: ServerConnection,
    program: ProgramId,
    launches: Rc<RefCell<Vec<ProgramId>>>,
    absent_paths: Rc<RefCell<Vec<String>>>,
    clock: Rc<dyn Clock>,
    output: Rc<TerminalOutput>,
}

impl<P: AsyncResourceProvider> GreyHackInterpreter<P> {
    pub async fn start(
        server: &ServerConnection,
        user: &str,
        options: InterpreterOptions,
        provider: P,
    ) -> Result<Self, GreyHackError> {
        Self::start_at(server, user, None, options, provider).await
    }

    pub async fn start_at(
        server: &ServerConnection,
        user: &str,
        path: Option<&str>,
        options: InterpreterOptions,
        provider: P,
    ) -> Result<Self, GreyHackError> {
        Self::start_in_terminal(server, user, path, false, options, provider).await
    }

    pub async fn start_in_terminal(
        server: &ServerConnection,
        user: &str,
        path: Option<&str>,
        safe_terminal: bool,
        options: InterpreterOptions,
        provider: P,
    ) -> Result<Self, GreyHackError> {
        let session = server
            .channel()
            .send_start_program(&StartProgram {
                user: user.into(),
                path: path.map(Into::into),
                safe_terminal,
            })?
            .await?;
        let options = InterpreterOptions {
            dialect: Dialect::GreyScript,
            ..options
        };
        let program = session.program;
        let clock = Rc::clone(&options.clock);

        let output = Rc::new(TerminalOutput::new(
            Rc::clone(&options.stdout),
            Rc::clone(&clock),
        ));

        output.gui().set_host(Rc::clone(&options.gui));

        let options = InterpreterOptions {
            stdout: Rc::clone(&output) as Rc<dyn Stdout>,
            ..options
        };

        server.register_output(program, Rc::clone(&output) as Rc<dyn Stdout>);

        let game = Game::new(server.clone(), session, Rc::clone(&output));
        let launches = Rc::clone(&game.launches);
        let absent_paths = Rc::clone(&game.absent_paths);
        let runner = ChildRunner::new(&options);
        let interpreter = register_game(Interpreter::new(options, provider), runner, game);

        Ok(Self {
            interpreter,
            server: server.clone(),
            program,
            launches,
            absent_paths,
            clock,
            output,
        })
    }

    #[must_use]
    pub fn with_admin(mut self, admin: bool) -> Self {
        self.interpreter.add_api(move |vm: &mut Vm| {
            if let Some(game) = vm.host_data_mut::<Game>() {
                game.admin = admin;
            }
        });

        self
    }

    pub async fn install_binary(&mut self, binary: &ProgramBinary) -> Result<(), GreyHackError> {
        let vm = self.interpreter.vm_mut().ok_or(GreyHackError::NoProgram)?;
        let game = vm.host_data::<Game>().ok_or(GreyHackError::NoGame)?;
        let program_path = game.session.program_path.clone();
        let write = ShellWriteBinary {
            program: self.program,
            shell: game.session.shell.reference(),
            folder: path::parent(&program_path).to_owned().into(),
            name: path::file_name(&program_path).to_owned().into(),
            source: binary.code.clone().into(),
            allow_import: false,
            source_map: (&binary.source_map).into(),
        };
        let response = self
            .server
            .channel()
            .send_shell_write_binary(&write)?
            .await?;

        if let Outcome::Failure(failure) = response {
            return Err(GreyHackError::WriteRefusal(failure));
        }

        let entry = vm.program().entry();
        let launches = Rc::clone(&vm.host_data_or_insert_with(LaunchCache::default).0);

        launches.borrow_mut().insert(
            create_launch_key(&program_path, &binary.code),
            CachedCode {
                entry,
                source_map: SourceMap::default(),
            },
        );

        Ok(())
    }

    #[must_use]
    pub fn absent_paths(&self) -> Vec<String> {
        self.absent_paths.borrow().clone()
    }

    #[must_use]
    pub fn program(&self) -> &ProgramId {
        &self.program
    }

    #[must_use]
    pub fn interpreter(&self) -> &Interpreter<P> {
        &self.interpreter
    }

    pub fn interpreter_mut(&mut self) -> &mut Interpreter<P> {
        &mut self.interpreter
    }

    pub fn send_output(&self) {
        self.output.send_now();
    }

    #[must_use]
    pub fn has_ended(&self) -> bool {
        self.server.has_ended(self.program)
    }

    pub async fn end(&self, reason: ClientEnd) {
        self.server.deregister(self.program);

        if let Ok(end) = self.server.channel().send_end_program(&EndProgram {
            program: self.program,
            reason,
        }) {
            let _ = end.await;
        }
    }

    pub async fn resume(&mut self) -> Result<RunResult, InterpreterError> {
        loop {
            let notice_count = self.server.notice_count();

            self.apply_program_ends();

            let notice = pin!(self.server.wait_for_notice(notice_count));

            if let Some(pause) = self.server.take_pause(self.tree()) {
                let _ = select(pin!(self.clock.sleep(pause)), notice).await;

                continue;
            }

            let run = pin!(self.interpreter.resume());

            if let Either::Left((result, _)) = select(run, notice).await {
                if let Err(InterpreterError::Runtime(error)) = &result
                    && !self.server.has_ended(self.program)
                {
                    let report = CrashReport {
                        error,
                        source_map: &SourceMap::default(),
                        launcher_frame_count: 0,
                    };

                    for line in report.create_lines() {
                        self.output.print(&line, PrintOptions::default());
                    }
                }

                // Greybel's context loop sends the last slice's changes, then closes the window and sends again.
                if !matches!(result, Ok(RunResult::Breakpoint(_))) {
                    self.output.send_after_pause().await;
                    self.output.gui().state().close_window_above(None);
                }

                self.output.send_after_pause().await;

                return result;
            }
        }
    }

    fn tree(&self) -> Vec<ProgramId> {
        std::iter::once(self.program)
            .chain(self.launches.borrow().iter().copied())
            .collect()
    }

    fn apply_program_ends(&mut self) {
        let depth = std::iter::once(self.program)
            .chain(self.launches.borrow().iter().copied())
            .position(|program| self.server.has_ended(program));

        if let (Some(depth), Some(vm)) = (depth, self.interpreter.vm_mut()) {
            vm.exit_contexts_n(depth);
        }
    }

    pub async fn run(&mut self) -> Result<RunResult, GreyHackError> {
        let outcome = match self.interpreter.start().await {
            Ok(()) => self.resume().await,
            Err(error) => Err(error),
        };

        if self.has_ended() {
            self.end(ClientEnd::Acknowledged).await;

            return Ok(RunResult::Complete);
        }

        self.end(match outcome {
            Ok(_) => ClientEnd::Finished,
            Err(_) => ClientEnd::Error,
        })
        .await;

        Ok(outcome?)
    }
}
