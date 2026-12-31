mod identity;
mod table;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::pin::pin;
use std::rc::Rc;
use std::time::Duration;

use duplex_scheduler::Clock as _;
use futures_util::future::{Either, select};
pub(super) use identity::ServiceIdentity;
use table::{ServiceClaim, ServiceTable};

use super::bridge::ChannelBridge;
use super::platform::ServiceLink;
use super::task::{RelayRequest, TaskStart};
use super::{Daemon, Platform};
use crate::protocol::server::{
    RelayChannel, ServiceConnectionFailure, ServiceFailure, ServiceInfo, ServiceScope,
    StartFailure, StartTask, TaskDescription, TaskInfo,
};

#[derive(Default)]
pub(super) struct ServiceRegistry {
    table: ServiceTable,
    task_services: RefCell<BTreeMap<u64, TaskServiceBinding>>,
}

#[derive(Default)]
pub(super) struct TaskServiceBinding {
    pub(super) links: Vec<ServiceLink>,
    exclusive_tasks: Vec<u64>,
    shared_tasks: Vec<u64>,
}

impl TaskServiceBinding {
    pub(super) fn release<P: Platform>(&self, daemon: &Rc<Daemon<P>>) {
        ServiceRegistry::stop_tasks(daemon, &self.exclusive_tasks, "its task ended");

        for &task in &self.shared_tasks {
            daemon.tasks.release_service(task);
        }
    }
}

impl ServiceRegistry {
    const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(60);
    const START_TIMEOUT: Duration = Duration::from_secs(60);

    async fn acquire<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        key: &ServiceIdentity,
        task: &TaskDescription,
    ) -> Result<ServiceInfo, StartFailure> {
        loop {
            let (info, is_new) = match self.table.claim(key) {
                ServiceClaim::Active(info) => (info, false),
                ServiceClaim::Wait(start) => (
                    start.await.unwrap_or_else(|_| {
                        Err(StartFailure::Service {
                            message: "the daemon stopped".to_owned(),
                        })
                    })?,
                    false,
                ),
                ServiceClaim::Shutdown(previous_task) => {
                    self.await_shutdown(daemon, previous_task).await?;

                    continue;
                }
                ServiceClaim::Start => {
                    let result = self.start(daemon, key, task.clone()).await;

                    self.table.settle(key, &result);

                    (result?, true)
                }
            };

            if daemon.tasks.retain_service(info.task).await {
                return Ok(info);
            }

            self.table.begin_shutdown(info.task);

            if is_new {
                return Err(StartFailure::Service {
                    message: format!(
                        "it ended right after it was ready{}",
                        daemon.tasks.format_log_text(info.task)
                    ),
                });
            }
        }
    }

    async fn await_shutdown<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        task: u64,
    ) -> Result<(), StartFailure> {
        let end = daemon.tasks.create_end_event(task);
        let sleep = daemon.platform.scheduler().sleep(Self::SHUTDOWN_TIMEOUT);

        if let Either::Left(_) = select(end, pin!(sleep)).await {
            return Ok(());
        }

        Self::stop_tasks(daemon, &[task], "it didn't exit after it stopped serving");

        Err(StartFailure::Service {
            message: format!(
                "its previous program didn't exit within {} seconds",
                Self::SHUTDOWN_TIMEOUT.as_secs()
            ),
        })
    }

    pub(super) fn begin_shutdown(&self, task: u64) {
        self.table.begin_shutdown(task);
    }

    pub(super) async fn start_for_task<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        message: &mut StartTask<'static>,
    ) -> Result<TaskServiceBinding, (StartFailure, TaskServiceBinding)> {
        let mut services = TaskServiceBinding::default();

        for service in message.services.to_vec() {
            let identity = match ServiceIdentity::from_key(&service.key) {
                Ok(identity) => identity,
                Err(failure) => return Err((failure, services)),
            };
            let start_result = match service.scope {
                ServiceScope::Shared => self
                    .acquire(daemon, &identity, &service.task)
                    .await
                    .inspect(|info| services.shared_tasks.push(info.task)),
                ServiceScope::Task => self
                    .start(daemon, &identity, service.task)
                    .await
                    .inspect(|info| services.exclusive_tasks.push(info.task)),
            };
            let info = match start_result {
                Ok(info) => info,
                Err(failure) => return Err((failure, services)),
            };

            if let (Some(argument), Some(endpoint)) = (&service.endpoint_argument, &info.endpoint) {
                message
                    .task
                    .arguments
                    .extend([argument.clone(), endpoint.trim().to_owned()]);
            }

            services.links.push(ServiceLink {
                service: info.task,
                channel: service.channel,
            });
        }

        Ok(services)
    }

    pub(super) fn assign(&self, task: u64, services: TaskServiceBinding) {
        self.task_services.borrow_mut().insert(task, services);
    }

    pub(super) fn finish_task<P: Platform>(&self, daemon: &Rc<Daemon<P>>, task: u64) {
        self.table.remove_task_service(task);

        let services = self.task_services.borrow_mut().remove(&task);

        if let Some(services) = services {
            services.release(daemon);
        }
    }

    pub(super) fn find(&self, key: &ServiceIdentity) -> Option<ServiceInfo> {
        self.table.find_active_service(key)
    }

    /// Initiates shutdown synchronously so subsequent requests cannot acquire the service.
    pub(super) fn stop<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        key: &ServiceIdentity,
    ) -> Result<u64, ServiceFailure> {
        let task = self
            .table
            .find_task(key)
            .ok_or(ServiceFailure::UnknownService)?;

        // A second stop would kill the service before it saves.
        if self.table.find_active_service(key).is_some() {
            self.table.begin_shutdown(task);
            Self::stop_tasks(daemon, &[task], "it was stopped");
        }

        Ok(task)
    }

    /// `StopService` responds after program exit releases its file locks.
    pub(super) async fn await_stop<P: Platform>(
        daemon: &Rc<Daemon<P>>,
        task: u64,
    ) -> Result<TaskInfo, ServiceFailure> {
        let _ = daemon.tasks.create_end_event(task).await;

        daemon
            .tasks
            .find_info(task)
            .ok_or(ServiceFailure::UnknownService)
    }

    pub(super) async fn connect<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        connection: u64,
        key: &ServiceIdentity,
        relays: &[RelayChannel],
    ) -> Result<ServiceInfo, ServiceConnectionFailure> {
        if !RelayRequest::has_valid_channels(relays) {
            return Err(ServiceConnectionFailure::InvalidChannel);
        }

        let info = self
            .table
            .find_active_service(key)
            .ok_or(ServiceConnectionFailure::UnknownService)?;
        let service = daemon
            .platform
            .launcher()
            .connect_service(info.task, info.endpoint.as_deref())
            .await
            .map_err(|message| ServiceConnectionFailure::Connection { message })?;
        let client = daemon
            .connections
            .find_transport(connection)
            .ok_or_else(|| ServiceConnectionFailure::Connection {
                message: "the connection closed".to_owned(),
            })?;
        let bridge = Rc::new(ChannelBridge::new(service.transport().clone(), relays));

        bridge
            .connect(&client, &daemon.platform.scheduler())
            .map_err(|error| ServiceConnectionFailure::Connection {
                message: ChannelBridge::<P::Driver>::describe_error(error).to_owned(),
            })?;
        service
            .start()
            .map_err(|error| ServiceConnectionFailure::Connection {
                message: error.to_string(),
            })?;
        daemon.connections.add_service_bridge(connection, bridge);

        if let Some(task) = daemon.connections.take_service_retention(connection, key) {
            daemon.tasks.release_service(task);
        }

        Ok(info)
    }

    /// The retention expires on `ConnectService` or connection closure, so a world reset can connect before the idle
    /// timeout.
    pub(super) async fn acquire_for_connection<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        connection: u64,
        key: ServiceIdentity,
        task: TaskDescription,
    ) -> Result<ServiceInfo, StartFailure> {
        let info = self.acquire(daemon, &key, &task).await?;

        if !daemon
            .connections
            .add_service_retention(connection, &key, info.task)
        {
            daemon.tasks.release_service(info.task);
        }

        Ok(info)
    }

    async fn start<P: Platform>(
        &self,
        daemon: &Rc<Daemon<P>>,
        key: &ServiceIdentity,
        mut task: TaskDescription,
    ) -> Result<ServiceInfo, StartFailure> {
        task.detached = true;

        let program = daemon.platform.launcher().locate(&task).await?;
        let message = StartTask {
            task,
            services: std::borrow::Cow::Owned(Vec::new()),
            relays: std::borrow::Cow::Owned(Vec::new()),
        };
        let id = TaskStart {
            daemon,
            connection: 0,
            controller: None,
            message,
            program: &program,
            services: &[],
        }
        .run()?;
        let ready_receiver = daemon.tasks.create_ready_receiver(id, key);
        let sleep = daemon.platform.scheduler().sleep(Self::START_TIMEOUT);

        daemon.publish(id);
        daemon.notify_activity();

        match select(ready_receiver, pin!(sleep)).await {
            Either::Left((Ok(endpoint), _)) => Ok(ServiceInfo { task: id, endpoint }),
            Either::Left((Err(_), _)) => Err(StartFailure::Service {
                message: format!(
                    "it ended before it was ready{}",
                    daemon.tasks.format_log_text(id)
                ),
            }),
            Either::Right(_) => {
                let _ = daemon
                    .tasks
                    .stop(daemon, id, "it wasn't ready within the start timeout");

                Err(StartFailure::Service {
                    message: format!(
                        "it wasn't ready within {} seconds{}",
                        Self::START_TIMEOUT.as_secs(),
                        daemon.tasks.format_log_text(id)
                    ),
                })
            }
        }
    }

    fn stop_tasks<P: Platform>(daemon: &Rc<Daemon<P>>, tasks: &[u64], reason: &str) {
        for &task in tasks {
            let _ = daemon.tasks.stop(daemon, task, reason);

            daemon.publish(task);
        }
    }
}
