use std::rc::Rc;

use duplex_relay::RelayError;
use duplex_transport::Driver;

use super::super::platform::ServiceLink;
use super::super::{Daemon, Platform};
use super::{TaskStart, TaskTable};
use crate::protocol::server::{AttachFailure, StartFailure, StartTask, TaskFailure, TaskInfo};

impl<D: Driver> TaskTable<D> {
    pub(in crate::daemon) async fn start_program<P: Platform<Driver = D>>(
        &self,
        daemon: &Rc<Daemon<P>>,
        connection: u64,
        message: StartTask<'static>,
        links: &[ServiceLink],
    ) -> Result<TaskInfo, StartFailure> {
        let program = daemon.platform.launcher().locate(&message.task).await?;
        let has_toolchain = program.toolchain_version.is_some();

        if !message.relays.is_empty()
            && let Some(task) = daemon.connections.find_task(connection)
        {
            return Err(StartFailure::RelayInUse { task });
        }

        let controller = daemon.connections.find_transport(connection);

        if controller.is_none() && !message.task.detached {
            return Err(StartFailure::Spawn {
                message: "the requesting connection closed before the task started".to_owned(),
            });
        }

        let id = TaskStart {
            daemon,
            connection,
            controller: controller.as_ref(),
            message,
            program: &program,
            services: links,
        }
        .run()?;

        if has_toolchain {
            daemon.create_toolchain_service().prune().await;
        }

        if self.find_controller(id) == Some(connection) {
            if daemon.connections.find_transport(connection).is_some() {
                daemon.connections.set_task(connection, Some(id));
            } else if self.release_controller(id) == Some(false) {
                let _ = self.stop(daemon, id, "its controlling connection closed");
            }
        }

        daemon.publish(id);
        daemon.notify_activity();

        self.find_info(id).ok_or(StartFailure::Spawn {
            message: "the task ended during startup".to_owned(),
        })
    }

    pub(in crate::daemon) async fn attach<P: Platform<Driver = D>>(
        &self,
        daemon: &Rc<Daemon<P>>,
        connection: u64,
        task: u64,
    ) -> Result<TaskInfo, AttachFailure> {
        let transport = daemon
            .connections
            .find_transport(connection)
            .ok_or(AttachFailure::UnknownTask)?;

        if let Some(other_task) = daemon
            .connections
            .find_task(connection)
            .filter(|other_task| *other_task != task)
        {
            return Err(AttachFailure::RelayInUse { task: other_task });
        }

        let (previous_controller, bridge) = self.claim(task, connection)?;

        if let Some(previous_controller) = previous_controller {
            daemon.connections.set_task(previous_controller, None);
        }

        daemon.connections.set_task(connection, Some(task));

        if let Err(error) = bridge
            .attach(&transport, &daemon.platform.scheduler())
            .await
        {
            if self.find_controller(task) == Some(connection) {
                self.release_controller(task);
                daemon.connections.set_task(connection, None);
                daemon.publish(task);
            }

            return Err(match error {
                RelayError::DuplicateEndpoint => AttachFailure::RelayInUse { task },
                _ => AttachFailure::Inactive,
            });
        }

        daemon.publish(task);

        self.find_info(task).ok_or(AttachFailure::Inactive)
    }

    pub(in crate::daemon) fn release<P: Platform<Driver = D>>(
        &self,
        daemon: &Rc<Daemon<P>>,
        connection: u64,
        task: u64,
    ) -> Result<TaskInfo, TaskFailure> {
        self.detach(task, connection)?;
        daemon.connections.set_task(connection, None);
        daemon.publish(task);

        self.find_info(task).ok_or(TaskFailure::Inactive)
    }

    pub(in crate::daemon) fn stop_on_request<P: Platform<Driver = D>>(
        &self,
        daemon: &Rc<Daemon<P>>,
        task: u64,
    ) -> Result<TaskInfo, TaskFailure> {
        daemon.services.begin_shutdown(task);
        self.stop(daemon, task, "it was stopped")?;

        self.find_info(task).ok_or(TaskFailure::Inactive)
    }
}
