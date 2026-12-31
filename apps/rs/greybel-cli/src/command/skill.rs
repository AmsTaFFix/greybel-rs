use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
use greybel_mcp::skills::{SkillInstallError, SkillInstallation};
use greyhack_setup::Platform;

use crate::report::Failure;

#[derive(Debug, Args)]
pub struct SkillCommand {
    #[command(subcommand)]
    action: SkillAction,
}

#[derive(Debug, Subcommand)]
enum SkillAction {
    /// Writes the Agent Skills for greybel's MCP tools into `.agents/skills` of the current folder, or of the home
    /// folder with --global: greyscript-coder, greyscript-reviewer, greyscript-qa, greyscript-architect,
    /// greyhack-assistant and greyhack-qa.
    Install(InstallArguments),
}

#[derive(Debug, Args)]
struct InstallArguments {
    /// Install into `~/.agents/skills`, for every project.
    #[arg(long, conflicts_with = "dir")]
    global: bool,
    /// Install into this skills folder instead.
    #[arg(long, value_name = "FOLDER")]
    dir: Option<PathBuf>,
    /// Replace skill folders of the same names that greybel didn't write.
    #[arg(long)]
    force: bool,
}

impl SkillCommand {
    pub fn run(self) -> Result<(), Failure> {
        let SkillAction::Install(arguments) = self.action;
        let folder = match (arguments.dir, arguments.global) {
            (Some(folder), _) => folder,
            (None, true) => SkillInstallation::resolve_skills_folder(&Self::find_home_folder()?),
            (None, false) => SkillInstallation::resolve_skills_folder(Path::new("")),
        };
        let installation = SkillInstallation {
            folder,
            force: arguments.force,
        };
        let folders = installation.install().map_err(|error| match error {
            SkillInstallError::UnmanagedSkill { .. } => Failure::from_input(error),
            SkillInstallError::Write { .. } => Failure::new("Skill error", error),
        })?;

        println!(
            "Installed {} skills in {}:",
            folders.len(),
            installation.folder.display()
        );

        for folder in folders {
            if let Some(name) = folder.file_name() {
                println!("  {}", name.to_string_lossy());
            }
        }

        Ok(())
    }

    fn find_home_folder() -> Result<PathBuf, Failure> {
        Platform::detect()
            .ok()
            .and_then(Platform::home)
            .ok_or_else(|| Failure::new("Skill error", "the home folder is unknown; use --dir"))
    }
}
