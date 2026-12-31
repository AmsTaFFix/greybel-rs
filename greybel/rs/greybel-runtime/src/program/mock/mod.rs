mod debugger;
mod deployment;
mod entry;
mod inspection;

use std::cell::RefCell;
use std::pin::pin;
use std::rc::Rc;

use futures_util::future::{Either, select};
use greybel_bundler::{AssetBundle, PackOverlay};
use greybel_core::SyntaxFeatures;
use greybel_deploy::{DeployPlan, Deployer};
use greybel_documents::{AsyncResourceProvider, Uri};
use greybel_interpreter::{
    InterpreterError, InterpreterOptions, Param, Pin, ProfileFlags, RunResult, StopLineIndex,
    Value, Vm,
};
use greybel_io::{GuiCensor, Io, TerminalExtension};
use greybel_terminal_extension::TerminalSize;
use greyhack_behaviour::{ROOT_USER, path};
use greyscript_intrinsics::protocol::ClientEnd;
use greyscript_intrinsics::{GreyHackInterpreter, ServerConnection};

use self::deployment::WorldTarget;
use super::assets::AssetCollection;
use super::binary::{self, BinaryTarget};
use crate::protocol::{
    Exit, Launch, LaunchFailure, LogMessage, ProfileReport, RunUser, SourceLocation, StopReason,
};
use crate::runtime::{CommandQueue, Host, RuntimeState};
use crate::uri::EditorUri as _;
use crate::world::LaunchWorld;

pub const PLAYER_USER: &str = "test";

const WORLD_DISCONNECT: &str =
    "the world server closed the connection: its world was reset or the server stopped";

const EVALUATION_GLOBAL: &str = "__greybel_evaluation";

type MockGame<H> = GreyHackInterpreter<PackOverlay<<H as Host>::Provider>>;

trait StartedGame {
    fn vm(&mut self) -> &mut Vm;
}

impl<P: AsyncResourceProvider> StartedGame for GreyHackInterpreter<P> {
    fn vm(&mut self) -> &mut Vm {
        self.interpreter_mut().vm_mut().expect("a started program")
    }
}

pub(crate) struct MockProgram<'r, H: Host> {
    state: &'r Rc<RuntimeState<H>>,
    commands: &'r mut CommandQueue,
    evaluation_value: Rc<RefCell<Option<Pin>>>,
    memory_limit: usize,
}

impl<'r, H: Host> MockProgram<'r, H> {
    pub(crate) async fn run(
        state: &'r Rc<RuntimeState<H>>,
        commands: &'r mut CommandQueue,
        launch: &Launch<'static>,
        seed: &str,
        memory_limit: u32,
        user: RunUser,
    ) -> Result<Exit, LaunchFailure> {
        let mut program = Self {
            state,
            commands,
            evaluation_value: Rc::default(),
            memory_limit: usize::try_from(memory_limit)
                .map_or(usize::MAX, |limit| limit.saturating_mul(1 << 20)),
        };
        let LaunchWorld {
            connection: world,
            guard: _guard,
        } = state.host.create_world(seed).await?;
        let user = match user {
            RunUser::User => PLAYER_USER,
            RunUser::Root => ROOT_USER,
        };

        let (assets, collection) = program.write_assets(launch, &world).await?;

        let mut game = program.start(launch, &world, user, &collection).await?;
        let control = &state.control;

        let is_pausable = launch.is_pausable();

        if is_pausable {
            game.vm().set_debug_control(Rc::clone(control));
        }

        if launch.debug
            && let Some(program) = game.interpreter().program()
        {
            state.attach_breakpoints(StopLineIndex::new(program));
        }

        if launch.debug && launch.stop_on_entry {
            state.stop_reason.set(Some(StopReason::Entry));
            control.pause();
        }

        // Report after compilation and installation so frame and key times start at the first statement.
        state.host.report_program_start();

        let (exit, end) = {
            let drive = pin!(program.drive(&mut game, is_pausable));

            match select(drive, pin!(world.wait_for_disconnect())).await {
                Either::Left((outcome, _)) => outcome,
                Either::Right(((), _)) => (
                    Exit::Crash {
                        message: WORLD_DISCONNECT.to_owned(),
                        stack: Vec::new(),
                    },
                    ClientEnd::Error,
                ),
            }
        };

        if let Some(assets) = &assets {
            for misplacement in assets.find_misplacements(&game.absent_paths()) {
                state.host.report_log(&LogMessage {
                    text: misplacement.into(),
                    location: None,
                    pack_module: None,
                });
            }
        }

        let profile = game.interpreter_mut().take_profile();

        game.end(end).await;

        if let Some(profile) = profile {
            state.host.report_profile(&ProfileReport::from(profile));
        }

        if launch.debug {
            state.report_breakpoints();
        }

        state.detach_breakpoints();
        state.terminal.take();
        state.stop_reason.set(None);
        control.resume();

        Ok(exit)
    }

    async fn write_assets(
        &self,
        launch: &Launch<'static>,
        world: &ServerConnection,
    ) -> Result<(Option<AssetBundle>, AssetCollection), LaunchFailure> {
        let mut collection = launch.collect_assets(&self.state.provider(launch)).await?;

        for message in collection.create_difference_messages() {
            self.state.host.report_log(&message);
        }

        let Some(assets) = collection
            .bundle
            .take()
            .filter(|assets| !assets.files.is_empty())
        else {
            return Ok((None, collection));
        };
        let target = WorldTarget {
            world,
            user: ROOT_USER,
            clock: self.state.host.clock(),
        };
        let plan = DeployPlan {
            assets: Some(assets.clone()),
            ..DeployPlan::default()
        };
        let report = Deployer::deploy(plan, &target, |_| {})
            .await
            .map_err(|failure| LaunchFailure::create_invalid(failure.to_string()))?;

        self.state.host.report_log(&LogMessage {
            text: report.summarize_assets(&assets).into(),
            location: None,
            pack_module: None,
        });

        Ok((Some(assets), collection))
    }

    async fn start(
        &self,
        launch: &Launch<'static>,
        world: &ServerConnection,
        user: &str,
        collection: &AssetCollection,
    ) -> Result<MockGame<H>, LaunchFailure> {
        let provider = || collection.overlay(self.state.provider(launch));
        let io = if launch.has_terminal_extension() {
            let size = launch
                .terminal_size
                .as_ref()
                .map_or(TerminalSize::DEFAULT, |area| {
                    TerminalSize::new(area.width, area.height)
                });
            let terminal = TerminalExtension::new(size, self.state.host.clock());
            let io = Rc::clone(&terminal).wrap(self.state.host.io(launch.key_release_delay()));

            self.state.terminal.replace(Some(terminal));

            io
        } else {
            self.state.host.io(launch.key_release_delay())
        };
        let Io { stdout, stdin, gui } = io;
        let options = InterpreterOptions {
            target: launch.entry.to_canonical(),
            params: launch.params.iter().map(ToString::to_string).collect(),
            environment: launch
                .variables
                .iter()
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
            debug: launch.debug,
            profile: ProfileFlags::from_bits(launch.profile.unwrap_or(0)),
            strict_mode: launch.strict_mode,
            syntax_features: SyntaxFeatures::without_names(
                launch
                    .disabled_syntax
                    .iter()
                    .flat_map(|names| names.iter())
                    .map(String::as_str),
            ),
            memory_limit: self.memory_limit,
            stdout,
            stdin,
            gui: Rc::new(
                GuiCensor::new(gui, launch.find_censor_modes())
                    .with_reads(launch.gui_reads.unwrap_or(false)),
            ),
            ..InterpreterOptions::new(self.state.host.clock())
        };
        let program_path = path::join(&path::home(user), &launch.program_name);
        let mut game =
            GreyHackInterpreter::start_at(world, user, Some(&program_path), options, provider())
                .await
                .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;
        let interpreter = game.interpreter_mut();
        let start_result = match interpreter.compile().await {
            Ok(_) => interpreter.start().await,
            Err(error) => Err(error),
        };

        if let Err(error) = start_result {
            let location = match &error {
                InterpreterError::Documents(error) => {
                    SourceLocation::from_syntax_error(error, &provider()).await
                }
                _ => None,
            };

            return Err(LaunchFailure::Invalid {
                message: error.to_string(),
                location,
            });
        }

        let provider = provider();
        let binary = binary::name_sources(
            binary::build(launch, &provider, BinaryTarget::Simulator).await?,
            Uri::slash_label,
        );

        game.install_binary(&binary)
            .await
            .map_err(|error| LaunchFailure::create_invalid(error.to_string()))?;

        let evaluation_value = Rc::clone(&self.evaluation_value);
        let vm = game.vm();
        let capture = vm.add_native([Param::new("value")], move |vm, arguments| {
            let pin = vm.pin(arguments.get("value").clone());

            if let Some(previous) = evaluation_value.borrow_mut().replace(pin) {
                vm.unpin(&previous);
            }

            Ok(Value::Null)
        });
        let api = vm.api();

        api.set(vm.heap_mut(), Value::from(EVALUATION_GLOBAL), capture);

        Ok(game)
    }

    async fn drive(&mut self, game: &mut MockGame<H>, is_pausable: bool) -> (Exit, ClientEnd) {
        let state = self.state;
        let pause = || {
            if is_pausable {
                state.stop_reason.set(Some(StopReason::Pause));
                state.control.pause();
            }
        };

        loop {
            let result = {
                let resume = pin!(self.state.run_with_yields(game.resume()));
                let editor = pin!(self.commands.await_termination(pause));

                match select(editor, resume).await {
                    Either::Left(_) => return (Exit::Termination, ClientEnd::Stopped),
                    Either::Right((result, _)) => result,
                }
            };

            match result {
                Ok(RunResult::Complete) if game.has_ended() => {
                    return (Exit::Termination, ClientEnd::Acknowledged);
                }
                Err(_) if game.has_ended() => return (Exit::Completion, ClientEnd::Acknowledged),
                Ok(RunResult::Complete) => return (Exit::Completion, ClientEnd::Finished),
                Ok(RunResult::Breakpoint(location)) => {
                    if let Some(exit) = self.serve_stop(game, location).await {
                        return (exit, ClientEnd::Stopped);
                    }
                }
                Err(InterpreterError::Runtime(error)) => {
                    let exit = Exit::Crash {
                        message: error.to_string(),
                        stack: error.stack.iter().map(SourceLocation::from).collect(),
                    };

                    return (exit, ClientEnd::Error);
                }
                Err(error) => {
                    let exit = Exit::Crash {
                        message: error.to_string(),
                        stack: Vec::new(),
                    };

                    return (exit, ClientEnd::Error);
                }
            }
        }
    }
}
