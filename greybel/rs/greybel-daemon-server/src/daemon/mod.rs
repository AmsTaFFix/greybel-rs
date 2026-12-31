mod bridge;
mod connection;
mod host;
mod platform;
mod service;
mod task;
mod toolchain;
mod update;

use std::cell::RefCell;
use std::pin::pin;
use std::rc::{Rc, Weak};
use std::time::Duration;

use connection::{ConnectionHandler, ConnectionTable};
use duplex_channel::ChannelOptions;
use duplex_provider::Provider;
use duplex_scheduler::Clock as _;
use duplex_transport::Transport;
use futures_channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use futures_util::StreamExt as _;
use futures_util::future::{Either, select};
use host::HostHandler;
pub use platform::{
    ConnectionPolicy, DaemonReplacement, Platform, ProgramEnd, ProgramInstance, ProgramLauncher,
    ProgramLocation, ServiceLink, ToolchainInstallMode, ToolchainProvider, UnavailableFeature,
    UpdateTarget,
};
use service::ServiceRegistry;
use task::{RelayRequest, TaskTable};
use toolchain::ToolchainService;
use update::UpdateService;

use crate::protocol::host::{Host, HostRouter as _};
use crate::protocol::server::{
    Server, ServerRouter as _, StartFailure, StartTask, TaskChange, TaskInfo,
};

enum DaemonEvent {
    Activity,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DaemonEnd {
    Idle,
    Shutdown,
}

pub struct Daemon<P: Platform> {
    this: Weak<Self>,
    platform: P,
    idle_timeout: Option<Duration>,
    connections: ConnectionTable<P>,
    tasks: TaskTable<P::Driver>,
    services: ServiceRegistry,
    events: UnboundedSender<DaemonEvent>,
    event_receiver: RefCell<Option<UnboundedReceiver<DaemonEvent>>>,
}

impl<P: Platform> Daemon<P> {
    #[must_use]
    pub fn new(platform: P, idle_timeout: Option<Duration>) -> Rc<Self> {
        let (events, event_receiver) = mpsc::unbounded();

        Rc::new_cyclic(|this| Self {
            this: Weak::clone(this),
            platform,
            idle_timeout,
            connections: ConnectionTable::default(),
            tasks: TaskTable::default(),
            services: ServiceRegistry::default(),
            events,
            event_receiver: RefCell::new(Some(event_receiver)),
        })
    }

    #[must_use]
    pub const fn platform(&self) -> &P {
        &self.platform
    }

    pub async fn run(&self) {
        let mut events = self
            .event_receiver
            .borrow_mut()
            .take()
            .expect("the daemon runs once");
        let end = self.serve(&mut events).await;

        self.platform.close_listener().await;

        if end == DaemonEnd::Idle {
            self.drain(&mut events).await;
        }

        self.stop_tasks().await;
        self.tasks.kill_all();
    }

    async fn serve(&self, events: &mut UnboundedReceiver<DaemonEvent>) -> DaemonEnd {
        loop {
            let is_idle = self.connections.is_empty() && !self.tasks.has_active_tasks();
            let event = match self.idle_timeout.filter(|_| is_idle) {
                Some(timeout) => {
                    let sleep = self.platform.scheduler().sleep(timeout);

                    match select(events.next(), pin!(sleep)).await {
                        Either::Left((event, _)) => event,
                        Either::Right(_) => return DaemonEnd::Idle,
                    }
                }
                None => events.next().await,
            };

            match event {
                Some(DaemonEvent::Activity) => {}
                Some(DaemonEvent::Shutdown) | None => return DaemonEnd::Shutdown,
            }
        }
    }

    async fn drain(&self, events: &mut UnboundedReceiver<DaemonEvent>) {
        while !self.connections.is_empty() || self.tasks.has_active_tasks() {
            match events.next().await {
                Some(DaemonEvent::Activity) => {}
                Some(DaemonEvent::Shutdown) | None => return,
            }
        }
    }

    async fn stop_tasks(&self) {
        let Some(daemon) = self.this.upgrade() else {
            return;
        };

        for id in self.tasks.active_ids() {
            let _ = self.tasks.stop(&daemon, id, "the daemon stopped");
        }

        let _ = self.tasks.create_idle_event().await;
    }

    /// Call before the transport starts: messages of unregistered channels are dropped.
    pub fn attach(self: &Rc<Self>, transport: &Transport<P::Driver>) {
        let id = self.connections.reserve_id();
        let mut server = Provider::<Server, _>::new(transport, ChannelOptions::default());
        let mut host = Provider::<Host, _>::new(transport, ChannelOptions::default());

        ConnectionHandler::new(Rc::downgrade(self), id).attach(&mut server);
        HostHandler::new(Rc::downgrade(self), id).attach(&mut host);
        host.subscribe_close({
            let daemon = Rc::downgrade(self);

            move |_| {
                if let Some(daemon) = daemon.upgrade() {
                    daemon.connections.remove_host(id);
                    daemon.notify_activity();
                }
            }
        });
        server.subscribe_close({
            let daemon = Rc::downgrade(self);

            move |_| {
                if let Some(daemon) = daemon.upgrade() {
                    daemon.close_connection(id);
                }
            }
        });

        let channel = server
            .listen()
            .expect("a new transport has no daemon channel")
            .into_channel();
        let host = host
            .listen()
            .expect("a new transport has no daemon host channel")
            .into_channel();

        self.connections.add(id, transport.clone(), channel, host);
        self.notify_activity();
    }

    const fn create_toolchain_service(&self) -> ToolchainService<'_, P> {
        ToolchainService::new(self)
    }

    const fn create_update_service(self: &Rc<Self>) -> UpdateService<'_, P> {
        UpdateService::new(self)
    }

    async fn start_task(
        self: &Rc<Self>,
        connection: u64,
        mut message: StartTask<'static>,
    ) -> Result<TaskInfo, StartFailure> {
        RelayRequest(&message).check()?;

        let services = match self.services.start_for_task(self, &mut message).await {
            Ok(services) => services,
            Err((failure, services)) => {
                services.release(self);

                return Err(failure);
            }
        };

        match self
            .tasks
            .start_program(self, connection, message, &services.links)
            .await
        {
            Ok(info) => {
                self.services.assign(info.id, services);

                Ok(info)
            }
            Err(failure) => {
                services.release(self);

                Err(failure)
            }
        }
    }

    fn notify_activity(&self) {
        let _ = self.events.unbounded_send(DaemonEvent::Activity);
    }

    fn request_shutdown(&self) {
        let _ = self.events.unbounded_send(DaemonEvent::Shutdown);
    }

    fn close_connection(&self, id: u64) {
        let Some(removal) = self.connections.remove(id) else {
            return;
        };

        for &task in &removal.service_retentions {
            self.tasks.release_service(task);
        }

        if let Some(task) = removal.task
            && let Some(is_persistent) = self.tasks.release_controller(task)
        {
            if !is_persistent && let Some(daemon) = self.this.upgrade() {
                let _ = self
                    .tasks
                    .stop(&daemon, task, "its controlling connection closed");
            }

            self.publish(task);
        }

        self.notify_activity();
    }

    fn publish(&self, task: u64) {
        let Some(overview) = self.tasks.find_info(task).map(|info| info.to_overview()) else {
            return;
        };

        for watcher in self.connections.watchers() {
            let _ = watcher.send(&TaskChange {
                task: overview.clone(),
            });
        }
    }

    fn finish(&self, task: u64, end: ProgramEnd) {
        let controller = self.tasks.finish(task, end, self.platform.now());

        if let Some(daemon) = self.this.upgrade() {
            self.services.finish_task(&daemon, task);
        }

        if let Some(controller) = controller {
            self.connections.release_task(controller, task);
        }

        self.publish(task);
        self.notify_activity();
    }
}
