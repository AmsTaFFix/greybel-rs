use clap::{Args, Subcommand};
use greybel_daemon_client::{ConnectFailure, DaemonClient, DaemonHostClient, DaemonUpdate};
use greybel_daemon_server::DaemonAccess;
use greybel_daemon_server::protocol::client::{TaskEnd, TaskOverview};

use super::CommandRuntime;
use super::toolchain::ToolchainCommand;
use crate::report::Failure;

#[derive(Debug, Args)]
pub struct DaemonCommand {
    #[command(subcommand)]
    action: DaemonAction,
}

#[derive(Debug, Subcommand)]
enum DaemonAction {
    /// Lists the tasks of the daemon: builds, runs and other programs of Greybel's apps.
    Tasks(TaskListCommand),
    /// Ends a task of the daemon and the programs it started.
    Kill(TaskKillCommand),
    /// Lists, installs and removes the versions of greybel that the daemon starts programs from.
    Toolchain(ToolchainCommand),
    /// Ends every task and stops the daemon.
    Stop {
        #[command(flatten)]
        port: DaemonPortOption,
    },
    /// Replaces the daemon with the daemon of the newest release, or of `--version`, which it installs. Refuses while
    /// tasks other than world servers run, unless `--force` stops them.
    Update {
        #[command(flatten)]
        port: DaemonPortOption,
        /// A version such as `0.4.1`; the newest release when omitted.
        #[arg(long, value_name = "VERSION")]
        version: Option<String>,
        /// Stops running tasks, such as runs and builds, before the update.
        #[arg(long)]
        force: bool,
    },
}

#[derive(Debug, Args)]
struct DaemonPortOption {
    /// Port of the daemon.
    #[arg(long = "daemon-port", visible_alias = "port", value_name = "PORT", env = "GREYBEL_DAEMON_PORT", default_value_t = DaemonAccess::DEFAULT_PORT)]
    number: u16,
}

#[derive(Debug, Args)]
struct TaskListCommand {
    #[command(flatten)]
    port: DaemonPortOption,
    /// Also lists tasks that ended.
    #[arg(long)]
    all: bool,
}

#[derive(Debug, Args)]
struct TaskKillCommand {
    /// ID of the task, as `greybel daemon tasks` lists it.
    task: u64,
    #[command(flatten)]
    port: DaemonPortOption,
}

impl DaemonCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        match self.action {
            DaemonAction::Tasks(command) => command.run(runtime),
            DaemonAction::Kill(command) => command.run(runtime),
            DaemonAction::Toolchain(command) => command.run(runtime),
            DaemonAction::Stop { port } => runtime.block_on(Self::stop(port.number)),
            DaemonAction::Update {
                port,
                version,
                force,
            } => runtime.block_on(Self::update(port.number, version.as_deref(), force)),
        }
    }

    async fn stop(port: u16) -> Result<(), Failure> {
        let is_stopped = DaemonHostClient::stop(&DaemonAccess::from_port(port))
            .await
            .map_err(|failure| Self::connect_failure(port, failure))?;

        if !is_stopped {
            return Err(Self::connect_failure(port, ConnectFailure::Absent { port }));
        }

        println!("The daemon on port {port} stopped.");

        Ok(())
    }

    async fn update(port: u16, version: Option<&str>, force: bool) -> Result<(), Failure> {
        let update = DaemonUpdate {
            version,
            requirement: None,
            force,
        }
        .run(&DaemonAccess::from_port(port))
        .await
        .map_err(|failure| Self::connect_failure(port, failure))?;
        let previous = update.previous_version;
        let result = update.result;

        if result.is_replacement {
            println!(
                "The daemon on port {port} was updated from greybel {previous} to {} (process {}).",
                result.version, result.pid
            );
        } else {
            println!(
                "The daemon on port {port} already is greybel {}.",
                result.version
            );
        }

        Ok(())
    }

    async fn connect(port: u16) -> Result<DaemonClient, Failure> {
        DaemonClient::connect(&DaemonAccess::from_port(port))
            .await
            .map_err(|failure| Self::connect_failure(port, failure))
    }

    fn connect_failure(port: u16, failure: ConnectFailure) -> Failure {
        match failure {
            ConnectFailure::Absent { .. } => {
                Failure::new("Daemon error", format!("No daemon runs on port {port}."))
            }
            failure => Failure::new("Daemon error", failure.to_string()),
        }
    }
}

impl TaskListCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        runtime.block_on(async {
            let client = DaemonCommand::connect(self.port.number).await?;
            let tasks = client
                .list_tasks()
                .await
                .map_err(|failure| Failure::new("Daemon error", failure.to_string()))?;
            let tasks: Vec<&TaskOverview> = tasks
                .iter()
                .filter(|task| self.all || task.end.is_none())
                .collect();

            if tasks.is_empty() {
                println!(
                    "{}",
                    if self.all {
                        "No tasks."
                    } else {
                        "No tasks run."
                    }
                );

                return Ok(());
            }

            println!("{:>5}  {:<8}  {:<22}  TITLE", "ID", "KIND", "STATE");

            for task in tasks {
                println!(
                    "{:>5}  {:<8}  {:<22}  {}",
                    task.id,
                    task.kind,
                    TaskRow(task).state(),
                    task.title
                );

                if let Some(progress) = &task.progress {
                    let progress_suffix = progress
                        .current
                        .zip(progress.total)
                        .map(|(current, total)| format!(" ({current} of {total})"))
                        .unwrap_or_default();

                    println!("{:>5}  {}{progress_suffix}", "", progress.text);
                }
            }

            Ok(())
        })
    }
}

impl TaskKillCommand {
    pub fn run(self, runtime: &CommandRuntime) -> Result<(), Failure> {
        runtime.block_on(async {
            let client = DaemonCommand::connect(self.port.number).await?;

            client.stop_task(self.task).await.map_err(|failure| {
                Failure::new(
                    "Daemon error",
                    format!("Task {} can't be stopped: {failure}", self.task),
                )
            })?;
            println!("Task {} is stopping.", self.task);

            Ok(())
        })
    }
}

struct TaskRow<'a>(&'a TaskOverview);

impl TaskRow<'_> {
    fn state(&self) -> String {
        let task = self.0;

        match &task.end {
            None if task.has_controller => "running".to_owned(),
            None if task.detached => "running, detached".to_owned(),
            None => "running, no client".to_owned(),
            Some(TaskEnd::Exit { code: Some(code) }) => format!("exited with {code}"),
            Some(TaskEnd::Exit { code: None }) => "exited".to_owned(),
            Some(TaskEnd::Termination { .. }) => "stopped".to_owned(),
            Some(TaskEnd::Failure { .. }) => "failed".to_owned(),
        }
    }
}
