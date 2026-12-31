use std::future::{Future, poll_fn};
use std::path::PathBuf;
use std::pin::pin;
use std::task::Poll;

use duplex_channel::{Channel, ChannelOptions, ConnectionState};
use duplex_client::{Client, ClientChannel, ClientCodec};
use duplex_core::{ClientSide, Peer, Protocol, ProviderSide};
use duplex_provider::{Provider, ProviderChannel, ProviderCodec};
use duplex_transport::Transport;
use greybel_daemon_server::protocol::client::{
    ChannelRole, Program, RelayChannel, ServiceUse, StartTask, TaskChange, TaskDescription,
    TaskEnd, TaskInfo, TaskKind,
};
use greybel_daemon_server::{DaemonAccess, NativeDriver};
use typecast_binary::Binary;

use crate::task_end::TaskEndWatch;
use crate::{ConnectFailure, DaemonClient, DaemonCommand};

#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("the daemon can't be used: {0}")]
    Daemon(#[from] ConnectFailure),
    #[error("the daemon couldn't start {program}: {message}")]
    Start { program: Program, message: String },
}

#[derive(Clone, Debug)]
pub struct ProgramRequest {
    pub program: Program,
    pub arguments: Vec<String>,
    pub kind: TaskKind,
    pub title: String,
    pub services: Vec<ServiceUse>,
    pub relays: Vec<RelayChannel>,
}

impl ProgramRequest {
    #[must_use]
    pub fn create_relay<P: Peer>(program_role: ChannelRole) -> RelayChannel {
        RelayChannel {
            channel: <P::Protocol as Protocol>::CHANNEL_ID,
            program_role,
        }
    }
}

/// The daemon ends the program when this is dropped.
#[derive(Clone)]
pub struct ProgramConnection {
    client: DaemonClient,
    task: TaskInfo,
    daemon_log: PathBuf,
    ends: TaskEndWatch,
}

impl ProgramConnection {
    const LOG_TAIL_LINES: usize = 40;

    #[must_use]
    pub const fn transport(&self) -> &Transport<NativeDriver> {
        self.client.transport()
    }

    pub fn open_channel<P>(&self) -> Result<ClientChannel<P, NativeDriver>, LaunchError>
    where
        P: Peer<Side = ClientSide>,
        P::Protocol: ClientCodec<Binary> + Protocol<Open = ()>,
    {
        Client::new(self.transport(), ChannelOptions::default())
            .connect()
            .map_err(|error| self.create_start_error(&error))
    }

    pub fn provide_channel<P>(&self) -> Result<ProviderChannel<P, NativeDriver>, LaunchError>
    where
        P: Peer<Side = ProviderSide>,
        P::Protocol: ProviderCodec<Binary>,
    {
        Provider::new(self.transport(), ChannelOptions::default())
            .listen()
            .map_err(|error| self.create_start_error(&error))
    }

    fn create_start_error(&self, error: &impl std::fmt::Display) -> LaunchError {
        LaunchError::Start {
            program: self.task.description.program,
            message: error.to_string(),
        }
    }

    #[must_use]
    pub const fn task(&self) -> &TaskInfo {
        &self.task
    }

    pub async fn await_startup<P: Peer, T>(
        &self,
        channel: &Channel<P, NativeDriver>,
        request: impl Future<Output = T>,
    ) -> Option<T> {
        let mut request = pin!(request);
        let mut end = pin!(self.ends.await_end());
        let response = poll_fn(|context| match request.as_mut().poll(context) {
            Poll::Ready(output) => Poll::Ready(Some(output)),
            Poll::Pending => end.as_mut().poll(context).map(|()| None),
        })
        .await;

        match response {
            Some(output) => Some(output),
            None if matches!(channel.state(), ConnectionState::Init(_)) => None,
            None => Some(request.await),
        }
    }

    pub async fn describe_failure(&self) -> Option<String> {
        let program = &self.task.description.program;

        match self.client.describe_task(self.task.id).await {
            Ok(task) => {
                let mut details = Vec::new();

                match task.end {
                    Some(TaskEnd::Exit { code: Some(code) }) => {
                        details.push(format!("{program} exited with code {code}"));
                    }
                    Some(TaskEnd::Exit { code: None }) => {
                        details.push(format!("{program} exited without an exit code"));
                    }
                    Some(TaskEnd::Termination { reason }) => {
                        details.push(format!("{program} was terminated: {reason}"));
                    }
                    Some(TaskEnd::Failure { message }) => {
                        details.push(format!("{program} failed: {message}"));
                    }
                    None => {}
                }

                if !task.log.is_empty() {
                    details.push(format!("{program} log:\n{}", task.log.join("\n")));
                }

                (!details.is_empty()).then(|| details.join("\n"))
            }
            Err(_) => std::fs::read_to_string(&self.daemon_log)
                .ok()
                .filter(|log| !log.trim().is_empty())
                .map(|log| Self::format_log_tail(&self.daemon_log, &log)),
        }
    }

    fn format_log_tail(path: &std::path::Path, log: &str) -> String {
        let mut lines: Vec<&str> = log.lines().rev().take(Self::LOG_TAIL_LINES).collect();

        lines.reverse();

        format!(
            "daemon log tail (up to {} lines) from {}:\n{}",
            Self::LOG_TAIL_LINES,
            path.display(),
            lines.join("\n")
        )
    }
}

#[derive(Clone, Debug)]
pub struct ProgramLauncher {
    access: DaemonAccess,
    command: DaemonCommand,
}

impl ProgramLauncher {
    #[must_use]
    pub const fn new(access: DaemonAccess, command: DaemonCommand) -> Self {
        Self { access, command }
    }

    #[must_use]
    pub const fn access(&self) -> &DaemonAccess {
        &self.access
    }

    #[must_use]
    pub const fn command(&self) -> &DaemonCommand {
        &self.command
    }

    pub async fn launch(&self, request: ProgramRequest) -> Result<ProgramConnection, LaunchError> {
        let client = DaemonClient::connect_or_start(&self.access, &self.command).await?;
        let ends = TaskEndWatch::default();

        client.channel().subscribe::<TaskChange>({
            let ends = ends.clone();

            move |change, _next| {
                if change.task.end.is_some() {
                    ends.record(change.task.id);
                }
            }
        });
        // Before the start, so a task that ends at once still reports its end.
        client.watch_tasks();

        let daemon_log = self.access.log_path();
        let start = StartTask {
            task: TaskDescription {
                program: request.program,
                toolchain: self.command.toolchain_request(),
                arguments: request.arguments,
                folder: None,
                kind: request.kind,
                title: request.title,
                detached: false,
            },
            services: request.services.into(),
            relays: request.relays.into(),
        };
        let task = client
            .start_task(&start)
            .await
            .map_err(|failure| LaunchError::Start {
                program: request.program,
                message: failure.to_string(),
            })?;

        ends.select(task.id);

        Ok(ProgramConnection {
            client,
            task,
            daemon_log,
            ends,
        })
    }
}
