use std::collections::BTreeMap;
use std::path::Path;
use std::pin::pin;
use std::rc::Rc;
use std::sync::Arc;

use clap::Args;
use greybel_core::{Dialect, ErrorCode, ParserOptions};
use greybel_documents_fs_provider::FsProvider;
use greybel_project::LaunchTarget;
use greybel_runtime::protocol::{Exit, LaunchFailure};

use super::CommandRuntime;
use super::options::{GuiModeOptions, ProjectOptions, Simulation, SourceOptions, WorldOptions};
use crate::report::Failure;
use crate::terminal::{RichTextScreen, TerminalLine, TerminalRuntime};

/// Relative imports resolve from the current directory.
const REPL_FILE: &str = "repl.src";

/// Stops at `debugger`, so entered code runs in the same program state.
const REPL_PROGRAM: &str = "debugger";

const PROMPT: &str = "> ";
const CONTINUATION_PROMPT: &str = "... ";

#[derive(Debug, Args)]
pub struct ReplCommand {
    #[command(flatten)]
    project: ProjectOptions,
    #[command(flatten)]
    simulation: Simulation,
    #[command(flatten)]
    sources: SourceOptions,
    #[command(flatten)]
    world: WorldOptions,
    #[command(flatten)]
    gui: GuiModeOptions,
}

impl ReplCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        let entry = FsProvider::create_uri(Path::new(REPL_FILE));
        let memory = Arc::new(BTreeMap::from([(entry.clone(), REPL_PROGRAM.to_owned())]));
        let mut project = self.project.current_project()?;

        self.sources.apply(&mut project.manifest);
        self.simulation.apply(&mut project.manifest);

        let launch = project.launch(&entry, LaunchTarget::Simulation, true);
        let split_rule =
            RichTextScreen::create_split_rule(project.manifest.run.line_limits.as_ref());
        let input = ReplInput::new(ParserOptions {
            strict_mode: project.manifest.source.strict_mode,
            syntax_features: project.manifest.source.syntax_settings().features(),
            ..ParserOptions::new(Dialect::GreyScript)
        });

        let windows = self.gui.create_windows();
        let terminal = TerminalRuntime {
            launcher: self.world.launcher()?,
            world: self.world.runtime_world()?,
            memory,
            root: FsProvider::read_current_folder(),
            split_rule,
            capture: None,
            feed: None,
            is_extension_active: launch.has_terminal_extension(),
            windows: Rc::clone(&windows),
        };

        let exit = runtime.block_on(async move {
            let (controller, mut stops, _) =
                terminal.start(&launch.environment).await.map_err(|error| {
                    LaunchFailure::Unreachable {
                        message: error.to_string(),
                    }
                })?;
            let mut exit = pin!(controller.launch(&launch));

            tokio::select! {
                exit = &mut exit => return exit,
                _ = stops.recv() => {}
            }

            println!("GreyScript REPL: enter code to run it, `exit` to end.");

            while let Some(code) = input.read().await {
                if code == "exit" {
                    break;
                }

                tokio::select! {
                    exit = &mut exit => return exit,
                    evaluation = controller.evaluate(code) => match evaluation {
                        Ok(Some(evaluation)) if evaluation.type_name != "null" => {
                            println!("{}", evaluation.value);
                        }
                        Ok(_) => {}
                        Err(failure) => eprintln!("{failure}"),
                    },
                }
            }

            controller.terminate();

            match exit.await {
                Ok(Exit::Termination) => Ok(Exit::Completion),
                exit => exit,
            }
        });

        runtime.block_on(windows.finish());

        Failure::check_exit(exit)
    }
}

struct ReplInput {
    parser: ParserOptions,
}

impl ReplInput {
    const fn new(parser: ParserOptions) -> Self {
        Self { parser }
    }

    async fn read(&self) -> Option<String> {
        let mut code = String::new();

        loop {
            let prompt = if code.is_empty() {
                PROMPT
            } else {
                CONTINUATION_PROMPT
            };
            let Some(line) = TerminalLine::new(prompt).read().await else {
                return (!code.is_empty()).then_some(code);
            };

            let line = line.trim_end_matches(['\n', '\r']);

            if line.trim().is_empty() {
                if code.is_empty() {
                    continue;
                }

                return Some(code);
            }

            if !code.is_empty() {
                code.push('\n');
            }

            code.push_str(line);

            if !self.is_incomplete(&code) {
                return Some(code);
            }
        }
    }

    fn is_incomplete(&self, code: &str) -> bool {
        let Err(error) = greybel_core::Ast::parse(code, self.parser.clone()) else {
            return false;
        };

        match error.code() {
            ErrorCode::UnclosedBlock | ErrorCode::UnclosedBlockComment => true,
            ErrorCode::ExpectedToken
            | ErrorCode::ExpectedExpression
            | ErrorCode::ExpectedCondition
            | ErrorCode::UnexpectedToken => error.span.start as usize >= code.trim_end().len(),
            _ => false,
        }
    }
}

#[cfg(test)]
#[path = "tests/repl.rs"]
mod tests;
