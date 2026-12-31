use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use crate::config::{GuestSystem, MachineConfig, Provider};

const PARALLELS_APPLICATION_PRLCTL: &str =
    "/Applications/Parallels Desktop.app/Contents/MacOS/prlctl";

const WINDOWS_LAUNCHER: &str = "launch.ps1";

/// `prlctl exec` fails now and then with `PrlJob_<id>: Invalid argument`, before or after it runs the command.
const PARALLELS_JOB_FAILURE: &str = "PrlJob_";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Privilege {
    User,
    Administrator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptExit {
    pub code: i32,
    /// The provider failed to run the script or to report its end; the script may not have run.
    pub is_provider_failure: bool,
}

pub trait GuestShell {
    fn start(&self) -> Result<()>;

    fn share_repository(&self, root: &Path) -> Result<String>;

    fn run_script(&self, script: &str, request: &str, privilege: Privilege) -> Result<ScriptExit>;
}

impl dyn GuestShell {
    pub fn create(config: &MachineConfig) -> Box<dyn GuestShell> {
        match config.provider {
            Provider::Parallels => Box::new(Parallels::new(config)),
        }
    }
}

pub struct Parallels {
    prlctl: PathBuf,
    id: String,
    system: GuestSystem,
    user: Option<String>,
}

impl Parallels {
    pub fn new(config: &MachineConfig) -> Self {
        Self {
            prlctl: config.prlctl.clone().unwrap_or_else(Self::find_prlctl),
            id: config.id.clone(),
            system: config.system,
            user: config.user.clone(),
        }
    }

    fn find_prlctl() -> PathBuf {
        let on_path = env::var_os("PATH")
            .into_iter()
            .flat_map(|paths| env::split_paths(&paths).collect::<Vec<_>>())
            .map(|folder| folder.join("prlctl"))
            .find(|path| path.is_file());

        on_path.unwrap_or_else(|| Path::new(PARALLELS_APPLICATION_PRLCTL).to_owned())
    }

    fn read_information(&self, key: &str) -> Result<Value> {
        let information: Value =
            serde_json::from_str(&self.run_prlctl(&["list", "--info", "--json", &self.id])?)?;

        Ok(information
            .get(0)
            .and_then(|machine| machine.get(key))
            .cloned()
            .unwrap_or(Value::Null))
    }

    fn read_shares(&self) -> Result<Value> {
        self.read_information("Host Shared Folders")
    }

    fn run_prlctl(&self, arguments: &[&str]) -> Result<String> {
        let output = Command::new(&self.prlctl)
            .args(arguments)
            .output()
            .with_context(|| format!("can't run {}", self.prlctl.display()))?;

        if !output.status.success() {
            bail!(
                "prlctl {} failed: {}",
                arguments.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }

        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn locate_launcher(script: &str) -> String {
        let folder = script.rsplit_once('\\').map_or("", |(folder, _)| folder);

        format!(r"{folder}\{WINDOWS_LAUNCHER}")
    }

    pub fn create_command(&self, script: &str, request: &str, privilege: Privilege) -> Command {
        let mut command = Command::new(&self.prlctl);

        command.arg("exec").arg(&self.id);
        if self.system == GuestSystem::Windows && privilege == Privilege::User {
            command.arg("--current-user");
        }

        match self.system {
            GuestSystem::Windows => command
                .args([
                    "powershell",
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                ])
                .arg(Self::locate_launcher(script))
                .arg("-Script")
                .arg(script)
                .arg("-RequestPath")
                .arg(request),
            GuestSystem::Linux => {
                if let (Privilege::User, Some(user)) = (privilege, &self.user) {
                    command.args(["sudo", "--user", user, "--set-home", "--"]);
                }

                command.arg("bash").arg(script).arg(request)
            }
        };

        command
    }
}

impl GuestShell for Parallels {
    /// Parallels pauses a machine that idles ("Pause idle"), and `prlctl exec` then waits until it runs again.
    fn start(&self) -> Result<()> {
        let state = self.read_information("State")?;

        match state.as_str() {
            Some("running") => {}
            Some("paused" | "suspended") => {
                eprintln!(
                    "vm: resuming the {} machine",
                    state.as_str().unwrap_or_default()
                );
                self.run_prlctl(&["resume", &self.id])?;
            }
            Some("stopped") => {
                eprintln!("vm: starting the stopped machine");
                self.run_prlctl(&["start", &self.id])?;
            }
            _ => bail!("the machine is {state}; start it in Parallels"),
        }

        Ok(())
    }

    fn share_repository(&self, root: &Path) -> Result<String> {
        let name = root
            .file_name()
            .with_context(|| format!("{} has no folder name", root.display()))?
            .to_string_lossy()
            .into_owned();
        let shares = self.read_shares()?;

        match shares
            .get(&name)
            .and_then(|share| share.get("path"))
            .and_then(Value::as_str)
        {
            Some(path) if Path::new(path) == root => {}
            Some(path) => bail!(
                "the machine shares {path} as `{name}`, not {}",
                root.display()
            ),
            None => {
                let root = root.to_string_lossy();

                self.run_prlctl(&[
                    "set",
                    &self.id,
                    "--shf-host-add",
                    &name,
                    "--path",
                    &root,
                    "--mode",
                    "rw",
                ])?;
            }
        }

        Ok(match self.system {
            GuestSystem::Windows => format!(r"\\Mac\{name}"),
            GuestSystem::Linux => format!("/media/psf/{name}"),
        })
    }

    fn run_script(&self, script: &str, request: &str, privilege: Privilege) -> Result<ScriptExit> {
        let output = self
            .create_command(script, request, privilege)
            .output()
            .with_context(|| format!("can't run {}", self.prlctl.display()))?;
        let errors = String::from_utf8_lossy(&output.stderr);

        eprint!("{errors}");

        Ok(ScriptExit {
            code: output.status.code().unwrap_or(1),
            is_provider_failure: !output.status.success() && errors.contains(PARALLELS_JOB_FAILURE),
        })
    }
}
