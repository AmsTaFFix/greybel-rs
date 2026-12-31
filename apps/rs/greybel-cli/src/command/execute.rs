use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;

use clap::{Args, ValueEnum};
use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_project::{LaunchTarget, Project};
use greybel_runtime::protocol::{
    Exit, GameCapture, GameCaptureFailure, Launch, LaunchFailure, SourceBreakpoint,
};
use greyhack_terminal_text::LineSplitRule;

use super::CommandRuntime;
use super::options::{
    GuiOptions, MessageHook, ProjectOptions, ScreenshotOptions, Simulation, SourceOptions,
    StreamOptions, VariableOptions, WorldOptions,
};
use crate::report::{Failure, Report};
use crate::terminal::{Debugger, RichTextScreen, TerminalLine, TerminalRuntime};

#[derive(Debug, Args)]
pub struct ExecuteCommand {
    #[command(flatten)]
    project: ProjectOptions,
    /// File to run [default: greybel.json's first entry].
    filepath: Option<PathBuf>,
    /// Program's `params` [default: greybel.json's].
    #[arg(short = 'p', long, num_args = 1..)]
    params: Option<Vec<String>>,
    /// Read the program's `params` from the terminal before execution.
    #[arg(short = 'i', long, conflicts_with = "params")]
    interactive: bool,
    /// Enable the terminal debugger and stop at `debugger` statements and breakpoints.
    #[arg(short = 'd', long)]
    debug: bool,
    /// Breakpoint, as `FILE:LINE`; implies `--debug`.
    #[arg(long = "break", value_name = "FILE:LINE")]
    breakpoints: Vec<String>,
    #[command(flatten)]
    simulation: Simulation,
    #[command(flatten)]
    world: WorldOptions,
    #[command(flatten)]
    variables: VariableOptions,
    #[command(flatten)]
    #[expect(
        dead_code,
        reason = "accepted as greybel-js accepts it: a run reports nothing but its failure"
    )]
    report: Report,
    /// Program execution environment.
    #[arg(
        long = "env-type",
        value_enum,
        ignore_case = true,
        default_value = "mock"
    )]
    env_type: EnvironmentType,
    #[command(flatten)]
    message_hook: MessageHook,
    /// Name of the binary the program runs as, in its home folder [default: myprogram].
    #[arg(long = "program-name", alias = "programName")]
    program_name: Option<String>,
    #[command(flatten)]
    sources: SourceOptions,
    #[command(flatten)]
    screenshot: ScreenshotOptions,
    #[command(flatten)]
    stream: StreamOptions,
    #[command(flatten)]
    gui: GuiOptions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum EnvironmentType {
    /// Use a simulated Grey Hack world.
    Mock,
    /// Use Grey Hack's single-player game through its message hook.
    #[value(alias = "ingame")]
    InGame,
}

struct ExecutionOutcome {
    exit: Result<Exit, LaunchFailure>,
    game_image: Option<Result<Vec<u8>, String>>,
    has_game_frame: bool,
}

impl ExecuteCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        let (mut launch, root, split_rule) = self.launch()?;

        if self.env_type == EnvironmentType::InGame
            && (self.screenshot.screenshot.is_some() || self.stream.stream.is_some())
        {
            launch.game_capture = Some(GameCapture {
                width: u32::from(self.screenshot.window_width),
                height: u32::from(self.screenshot.window_height),
                frames: self.stream.stream.is_some(),
            });
        }

        let (windows, has_reads) = self.gui.create_windows(self.target())?;

        if has_reads {
            launch.gui_reads = Some(true);
        }

        let breakpoints = self.breakpoints().map_err(Failure::from_input)?;
        let capture = self.screenshot.capture();
        let (server, feed) = self.stream.start(runtime, split_rule)?.unzip();
        let terminal = TerminalRuntime {
            launcher: self.world.launcher()?,
            world: self.world.runtime_world()?,
            memory: Arc::default(),
            root,
            split_rule,
            capture: capture.clone(),
            feed,
            is_extension_active: launch.has_terminal_extension(),
            windows: Rc::clone(&windows),
        };
        let ExecutionOutcome {
            exit,
            game_image,
            has_game_frame,
        } = Self::run_program(runtime, launch, &breakpoints, terminal);

        runtime.block_on(windows.finish());
        StreamOptions::finish(runtime, server);
        if self.stream.stream.is_some() {
            if has_game_frame {
                eprintln!("Terminal stream frames drawn by Grey Hack.");
            } else if let Some(result) = &game_image {
                let reason = match result {
                    Ok(_) => "Grey Hack sent no frames.".to_owned(),
                    Err(reason) => reason.clone(),
                };

                eprintln!("Terminal stream frames drawn by the simulator: {reason}");
            }
        }

        self.screenshot
            .write(capture.as_ref(), split_rule, game_image.as_ref())?;
        self.gui.write_screenshot(&windows)?;

        Failure::check_exit(exit)
    }

    fn launch(&self) -> Result<(Launch<'static>, Uri, LineSplitRule), Failure> {
        let (mut project, entry) = self.entry()?;
        let manifest = &mut project.manifest;

        self.sources.apply(manifest);
        self.simulation.apply(manifest);

        if let Some(name) = &self.program_name {
            manifest.run.program_name.clone_from(name);
        }

        if self.interactive {
            manifest.run.params = TerminalLine::new("Params: ")
                .read_words()
                .map_err(|error| Failure::from_input(ParameterError::Read(error)))?;
        } else if let Some(params) = &self.params {
            manifest.run.params.clone_from(params);
        }

        let place = self.target();

        self.variables.apply(&mut project.run_variables)?;

        let launch = project.launch(&entry, place, self.debug || !self.breakpoints.is_empty());

        let root = project.root.clone().unwrap_or_else(|| {
            FsProvider::path(&entry)
                .and_then(|path| path.parent().map(FsProvider::create_uri))
                .unwrap_or_else(|| entry.clone())
        });

        Ok((
            launch,
            root,
            RichTextScreen::create_split_rule(project.manifest.run.line_limits.as_ref()),
        ))
    }

    const fn target(&self) -> LaunchTarget {
        match self.env_type {
            EnvironmentType::Mock => LaunchTarget::Simulation,
            EnvironmentType::InGame => LaunchTarget::Game {
                port: self.message_hook.port,
            },
        }
    }

    fn entry(&self) -> Result<(Project, Uri), Failure> {
        let Some(filepath) = &self.filepath else {
            let project = self.project.current_project()?;
            let entry = project.entries().into_iter().next();

            return entry.map(|entry| (project, entry)).ok_or_else(|| {
                Failure::from_input("Name the file to run, or the entries of greybel.json.")
            });
        };

        if !filepath.is_file() {
            return Err(Failure::from_input(format!(
                "{} isn't a file.",
                filepath.display()
            )));
        }

        let entry = FsProvider::create_uri(filepath);

        Ok((self.project.open_project(&entry)?, entry))
    }

    fn breakpoints(&self) -> Result<BTreeMap<String, Vec<SourceBreakpoint>>, BreakpointError> {
        let mut breakpoints: BTreeMap<String, Vec<SourceBreakpoint>> = BTreeMap::new();

        for breakpoint in &self.breakpoints {
            let (file, line) = breakpoint
                .rsplit_once(':')
                .and_then(|(file, line)| Some((file, line.parse::<u32>().ok()?)))
                .ok_or_else(|| BreakpointError::Invalid {
                    breakpoint: breakpoint.clone(),
                })?;

            breakpoints
                .entry(FsProvider::create_uri(Path::new(file)).to_string())
                .or_default()
                .push(SourceBreakpoint {
                    line,
                    condition: None,
                    hit_condition: None,
                    log_message: None,
                });
        }

        Ok(breakpoints)
    }

    fn run_program(
        command_runtime: &CommandRuntime,
        launch: Launch<'static>,
        breakpoints: &BTreeMap<String, Vec<SourceBreakpoint>>,
        terminal: TerminalRuntime,
    ) -> ExecutionOutcome {
        command_runtime.block_on(async move {
            let (runtime, mut stops, has_game_frame) =
                match terminal.start(&launch.environment).await {
                    Ok(start) => start,
                    Err(error) => {
                        return ExecutionOutcome {
                            exit: Err(LaunchFailure::Unreachable {
                                message: error.to_string(),
                            }),
                            game_image: None,
                            has_game_frame: false,
                        };
                    }
                };

            for (uri, breakpoints) in breakpoints {
                runtime.set_breakpoints(uri, breakpoints).await;
            }

            let debugger = Debugger::new(&runtime);
            let mut exit = pin!(runtime.launch(&launch));

            let exit = loop {
                tokio::select! {
                    exit = &mut exit => break exit,
                    Some(notice) = stops.recv() => debugger.serve(&notice).await,
                }
            };
            let game_image = match launch.game_capture {
                Some(capture) => Some(
                    runtime
                        .capture_game_terminal(capture.width, capture.height)
                        .await
                        .map(|image| image.png.0)
                        .map_err(|failure| match failure {
                            GameCaptureFailure::Unavailable { message } => message,
                        }),
                ),
                None => None,
            };

            ExecutionOutcome {
                exit,
                game_image,
                has_game_frame: has_game_frame.get(),
            }
        })
    }
}

#[derive(Debug, thiserror::Error)]
enum BreakpointError {
    #[error("The breakpoint {breakpoint} isn't FILE:LINE.")]
    Invalid { breakpoint: String },
}

#[derive(Debug, thiserror::Error)]
enum ParameterError {
    #[error("{0}")]
    Read(#[source] io::Error),
}
