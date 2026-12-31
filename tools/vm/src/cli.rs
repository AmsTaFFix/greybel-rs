use std::path::{Path, PathBuf};
use std::process::{Command as Process, ExitCode};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use vm::config::{CONFIG_FILE, VmConfig};
use vm::session::MachineSession;

/// Runs repository commands in virtual machines configured in `vm.local.toml`.
#[derive(Parser)]
#[command(name = "vm")]
pub struct Cli {
    /// Machine configuration (default: `vm.local.toml` at the repository root).
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Copies the working tree, uncommitted changes included, into the guest's clone.
    Sync { machine: String },
    /// Syncs, then runs a command in the guest's clone, for example `cargo vm run windows -- cargo nextest run`.
    Run {
        machine: String,
        /// Repository-relative folder to run the command in.
        #[arg(long)]
        directory: Option<String>,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Syncs, then runs `reman test <arguments>` in the guest, after downloading reman.lock's workers.
    Test {
        machine: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        arguments: Vec<String>,
    },
    /// Ends the test processes a run left in the guest.
    Clean { machine: String },
    /// Scans repository files in the guest with Windows Defender, outside the excluded build folder.
    Scan {
        machine: String,
        #[arg(required = true)]
        paths: Vec<String>,
    },
    /// Installs the toolchains the repository needs in the guest, then syncs.
    Provision { machine: String },
}

impl Cli {
    pub fn run(self) -> Result<ExitCode> {
        let root = Self::find_root()?;
        let config = VmConfig::read(&self.config.unwrap_or_else(|| root.join(CONFIG_FILE)))?;
        let code = match self.command {
            Command::Sync { machine } => {
                Self::open(&root, &config, &machine)?.run(Vec::new(), None)?
            }
            Command::Run {
                machine,
                directory,
                command,
            } => Self::open(&root, &config, &machine)?.run(command, directory)?,
            Command::Test { machine, arguments } => {
                let session = Self::open(&root, &config, &machine)?;
                let install = ["reman", "workers", "install"].map(str::to_owned).to_vec();
                let command = ["reman", "test"]
                    .into_iter()
                    .map(str::to_owned)
                    .chain(arguments)
                    .collect();

                match session.run(install, None)? {
                    0 => session.run(command, None)?,
                    code => code,
                }
            }
            Command::Clean { machine } => Self::open(&root, &config, &machine)?.clean()?,
            Command::Scan { machine, paths } => {
                Self::open(&root, &config, &machine)?.scan(paths)?
            }
            Command::Provision { machine } => Self::open(&root, &config, &machine)?.provision()?,
        };

        Ok(ExitCode::from(u8::try_from(code).unwrap_or(1)))
    }

    fn open<'a>(root: &Path, config: &'a VmConfig, machine: &str) -> Result<MachineSession<'a>> {
        MachineSession::new(root, machine, config.machine(machine)?)
    }

    fn find_root() -> Result<PathBuf> {
        let output = Process::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .context("can't run git")?;

        if !output.status.success() {
            bail!("run vm inside the repository");
        }

        Ok(PathBuf::from(
            String::from_utf8_lossy(&output.stdout).trim(),
        ))
    }
}
