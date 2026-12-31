mod build;
mod daemon;
mod doctor;
mod execute;
mod import;
mod init;
mod mcp;
mod options;
mod pack;
mod repl;
mod runtime;
mod skill;
mod toolchain;
mod ui;
mod world;

use std::process::ExitCode;

use clap::{CommandFactory as _, Parser, Subcommand};
use greybel_toolchain::ToolchainName;
pub use runtime::CommandRuntime;
pub use ui::UiCommand;

use crate::update::UpdateReminder;

#[derive(Debug, Parser)]
#[command(name = "greybel", version = ToolchainName::current(), about = "Tools for GreyScript")]
pub struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Creates a project's greybel.json with its entries and default seed.
    Init(init::InitCommand),
    /// Transpiles GreyScript files with their imports, then writes installers and in-game builds.
    Build(build::BuildCommand),
    /// Copies files into Grey Hack without transformation.
    Import(import::ImportCommand),
    /// Packs greybel.json's build.pack images into upload files for greybel.upload and rewrites their modules.
    Pack(pack::PackCommand),
    /// Runs a GreyScript program in a simulated world or Grey Hack.
    Execute(execute::ExecuteCommand),
    /// Evaluates entered GreyScript code in a simulated Grey Hack world.
    Repl(repl::ReplCommand),
    /// Launches the web editor.
    Ui(ui::UiCommand),
    /// Exposes greybel tools to models over the Model Context Protocol on stdin/stdout.
    Mcp(mcp::McpCommand),
    /// Installs Agent Skills that show agents how to use the MCP tools.
    Skill(skill::SkillCommand),
    /// Lists, deletes, locates or resets the simulated worlds of this machine's daemon, shared by commands and editors.
    World(world::WorldCommand),
    /// Checks greybel, its daemon and Grey Hack's setup, and applies the fixes, such as updates and the message hook.
    Doctor(doctor::DoctorCommand),
    /// Installs or removes BepInEx and the message hook in Grey Hack, and sets the hook's port and features.
    Game(greyhack_setup::cli::SetupCli),
    /// Lists and ends the tasks of this machine's daemon, manages its toolchains, and stops or updates it.
    Daemon(daemon::DaemonCommand),
}

impl Cli {
    pub fn run(self, runtime: &CommandRuntime) -> ExitCode {
        let Some(command) = self.command else {
            return match Self::command().print_help() {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            };
        };

        let reminder = command
            .reminds_of_updates()
            .then(UpdateReminder::new)
            .flatten();

        if let Some(reminder) = &reminder {
            reminder.refresh();
        }

        let code = command.run(runtime);

        if let Some(notice) = reminder.as_ref().and_then(UpdateReminder::notice) {
            eprintln!("{notice}");
        }

        code
    }
}

impl Command {
    fn reminds_of_updates(&self) -> bool {
        !matches!(
            self,
            Self::Mcp(_) | Self::Doctor(_) | Self::World(_) | Self::Daemon(_)
        )
    }

    fn run(self, runtime: &CommandRuntime) -> ExitCode {
        let result = match self {
            Self::Init(command) => command.run(),
            Self::Build(command) => command.run(runtime),
            Self::Import(command) => command.run(runtime),
            Self::Pack(command) => command.run(runtime),
            Self::Execute(command) => command.run(runtime),
            Self::Repl(command) => command.run(runtime),
            Self::Ui(command) => command.run(),
            Self::Mcp(command) => command.run(runtime),
            Self::Skill(command) => command.run(),
            Self::World(command) => command.run(runtime),
            Self::Doctor(command) => return command.run(),
            Self::Game(arguments) => return arguments.run(),
            Self::Daemon(command) => command.run(runtime),
        };

        match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(failure) => {
                failure.report();

                ExitCode::FAILURE
            }
        }
    }
}
