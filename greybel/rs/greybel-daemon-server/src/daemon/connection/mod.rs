mod table;

use std::convert::Infallible;
use std::rc::Weak;

use duplex_channel::{NextMessage, NextNotification, Responder};
use duplex_provider::PendingConnection;
use duplex_scheduler::Scheduler as _;
pub(super) use table::ConnectionTable;

use super::service::{ServiceIdentity, ServiceRegistry};
use super::{Daemon, Platform, ToolchainInstallMode};
use crate::protocol::server::{
    AccessRefusal, AttachFailure, AttachTask, ConnectService, Daemon as DaemonProtocol,
    DaemonCredentials, DescribeTask, DetachTask, FindService, FindToolchain, ListTasks,
    ListToolchains, ListWorkspaces, OpenWorkspace, OpenWorkspaceRef, ProvideToolchain,
    RemoveToolchain, ServerRouter, ServiceConnectionFailure, ServiceFailure, ServiceInfo,
    StartFailure, StartService, StartTask, StopService, StopTask, TaskFailure, TaskInfo,
    TaskLookupFailure, TaskOverview, ToolchainFailure, ToolchainInfo, ToolchainLookupFailure,
    WatchTasks, Workspace,
};

pub(super) struct ConnectionHandler<P: Platform> {
    daemon: Weak<Daemon<P>>,
    connection: u64,
}

impl<P: Platform> ConnectionHandler<P> {
    pub(super) const fn new(daemon: Weak<Daemon<P>>, connection: u64) -> Self {
        Self { daemon, connection }
    }
}

impl<P: Platform> ServerRouter for ConnectionHandler<P> {
    fn handle_connect(
        &self,
        credentials: DaemonCredentials,
        connection_request: PendingConnection<DaemonProtocol>,
    ) {
        let Some(daemon) = self.daemon.upgrade() else {
            return;
        };

        if daemon
            .platform
            .connection_policy()
            .authorizes(&credentials.token)
        {
            connection_request.accept(daemon.platform.connection_policy().info());
        } else {
            connection_request.deny(AccessRefusal::InvalidToken);
        }
    }

    fn handle_stop_service(
        &self,
        message: StopService,
        responder: Responder<TaskInfo, ServiceFailure>,
        _next: NextMessage<StopService>,
    ) {
        let Ok(key) = ServiceIdentity::from_key(&message.key) else {
            responder.fail(ServiceFailure::UnknownService);

            return;
        };

        let Some(daemon) = self.daemon.upgrade() else {
            return;
        };
        let task = match daemon.services.stop(&daemon, &key) {
            Ok(task) => task,
            Err(failure) => {
                responder.fail(failure);

                return;
            }
        };

        daemon.platform.scheduler().spawn(Box::pin(async move {
            match ServiceRegistry::await_stop(&daemon, task).await {
                Ok(info) => responder.respond(info),
                Err(failure) => responder.fail(failure),
            }
        }));
    }

    fn handle_find_service(
        &self,
        message: FindService,
        responder: Responder<ServiceInfo, ServiceFailure>,
        _next: NextMessage<FindService>,
    ) {
        let info = ServiceIdentity::from_key(&message.key)
            .ok()
            .and_then(|key| self.daemon.upgrade()?.services.find(&key));

        match info {
            Some(info) => responder.respond(info),
            None => responder.fail(ServiceFailure::UnknownService),
        }
    }

    fn handle_start_service(
        &self,
        message: StartService,
        responder: Responder<ServiceInfo, StartFailure>,
        _next: NextMessage<StartService>,
    ) {
        let key = match ServiceIdentity::from_key(&message.key) {
            Ok(key) => key,
            Err(failure) => {
                responder.fail(failure);

                return;
            }
        };

        if let Some(daemon) = self.daemon.upgrade() {
            let connection = self.connection;
            let task = message.task;

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon
                    .services
                    .acquire_for_connection(&daemon, connection, key, task)
                    .await
                {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_start_task(
        &self,
        message: StartTask,
        responder: Responder<TaskInfo, StartFailure>,
        _next: NextMessage<StartTask>,
    ) {
        let Some(daemon) = self.daemon.upgrade() else {
            return;
        };

        let connection = self.connection;
        let message = StartTask {
            task: message.task,
            services: std::borrow::Cow::Owned(message.services.into_owned()),
            relays: std::borrow::Cow::Owned(message.relays.into_owned()),
        };

        daemon.platform.scheduler().spawn(Box::pin(async move {
            match daemon.start_task(connection, message).await {
                Ok(info) => responder.respond(info),
                Err(failure) => responder.fail(failure),
            }
        }));
    }

    fn handle_attach_task(
        &self,
        message: AttachTask,
        responder: Responder<TaskInfo, AttachFailure>,
        _next: NextMessage<AttachTask>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let connection = self.connection;

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon.tasks.attach(&daemon, connection, message.task).await {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_detach_task(
        &self,
        message: DetachTask,
        responder: Responder<TaskInfo, TaskFailure>,
        _next: NextMessage<DetachTask>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            match daemon.tasks.release(&daemon, self.connection, message.task) {
                Ok(info) => responder.respond(info),
                Err(failure) => responder.fail(failure),
            }
        }
    }

    fn handle_stop_task(
        &self,
        message: StopTask,
        responder: Responder<TaskInfo, TaskFailure>,
        _next: NextMessage<StopTask>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            match daemon.tasks.stop_on_request(&daemon, message.task) {
                Ok(info) => responder.respond(info),
                Err(failure) => responder.fail(failure),
            }
        }
    }

    fn handle_list_tasks(
        &self,
        _message: ListTasks,
        responder: Responder<Vec<TaskOverview>, Infallible>,
        _next: NextMessage<ListTasks>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            responder.respond(daemon.tasks.list());
        }
    }

    fn handle_describe_task(
        &self,
        message: DescribeTask,
        responder: Responder<TaskInfo, TaskLookupFailure>,
        _next: NextMessage<DescribeTask>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            match daemon.tasks.find_info(message.task) {
                Some(info) => responder.respond(info),
                None => responder.fail(TaskLookupFailure::UnknownTask),
            }
        }
    }

    fn handle_watch_tasks(&self, _message: WatchTasks, _next: NextNotification<WatchTasks>) {
        if let Some(daemon) = self.daemon.upgrade() {
            daemon.connections.watch(self.connection);
        }
    }

    fn handle_open_workspace(
        &self,
        message: OpenWorkspaceRef<'_>,
        _next: NextNotification<OpenWorkspace>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            daemon.connections.open_workspace(
                self.connection,
                Workspace {
                    folder: message.workspace.folder.to_string(),
                    name: message.workspace.name.to_string(),
                    client: message.workspace.client.to_string(),
                },
            );
        }
    }

    fn handle_list_workspaces(
        &self,
        _message: ListWorkspaces,
        responder: Responder<Vec<Workspace>, Infallible>,
        _next: NextMessage<ListWorkspaces>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            responder.respond(daemon.connections.workspaces());
        }
    }

    fn handle_list_toolchains(
        &self,
        _message: ListToolchains,
        responder: Responder<Vec<ToolchainInfo>, Infallible>,
        _next: NextMessage<ListToolchains>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            daemon.platform.scheduler().spawn(Box::pin(async move {
                responder.respond(daemon.create_toolchain_service().list().await)
            }));
        }
    }

    fn handle_provide_toolchain(
        &self,
        message: ProvideToolchain,
        responder: Responder<ToolchainInfo, ToolchainLookupFailure>,
        _next: NextMessage<ProvideToolchain>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let toolchain = message.toolchain.clone();

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon
                    .create_toolchain_service()
                    .locate(&toolchain, ToolchainInstallMode::Install)
                    .await
                {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_connect_service(
        &self,
        message: ConnectService,
        responder: Responder<ServiceInfo, ServiceConnectionFailure>,
        _next: NextMessage<ConnectService>,
    ) {
        let Ok(key) = ServiceIdentity::from_key(&message.key) else {
            responder.fail(ServiceConnectionFailure::UnknownService);

            return;
        };

        if let Some(daemon) = self.daemon.upgrade() {
            let connection = self.connection;
            let relays = message.relays.to_vec();

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon
                    .services
                    .connect(&daemon, connection, &key, &relays)
                    .await
                {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_find_toolchain(
        &self,
        message: FindToolchain,
        responder: Responder<ToolchainInfo, ToolchainLookupFailure>,
        _next: NextMessage<FindToolchain>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let toolchain = message.toolchain.clone();

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon
                    .create_toolchain_service()
                    .locate(&toolchain, ToolchainInstallMode::Lookup)
                    .await
                {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }

    fn handle_remove_toolchain(
        &self,
        message: RemoveToolchain,
        responder: Responder<ToolchainInfo, ToolchainFailure>,
        _next: NextMessage<RemoveToolchain>,
    ) {
        if let Some(daemon) = self.daemon.upgrade() {
            let version = message.version.to_string();

            daemon.platform.scheduler().spawn(Box::pin(async move {
                match daemon.create_toolchain_service().remove(&version).await {
                    Ok(info) => responder.respond(info),
                    Err(failure) => responder.fail(failure),
                }
            }));
        }
    }
}
