use std::rc::{Rc, Weak};

use duplex_channel::ChannelOptions;
use duplex_provider::Provider;
use duplex_scheduler::Scheduler as _;
use duplex_transport::Transport;
use futures_util::StreamExt as _;

use super::super::bridge::ChannelBridge;
use super::super::platform::{ProgramInstance, ProgramLocation, ServiceLink};
use super::super::{Daemon, Platform};
use super::report::TaskReportHandler;
use super::text_tail::TextTail;
use super::{TaskEntry, TaskReport};
use crate::protocol::server::{StartFailure, StartTask, TaskInfo};
use crate::protocol::supervisor::{Supervisor, SupervisorRouter as _};

pub(in crate::daemon) struct TaskStart<'a, P: Platform> {
    pub daemon: &'a Rc<Daemon<P>>,
    pub connection: u64,
    pub controller: Option<&'a Transport<P::Driver>>,
    pub message: StartTask<'static>,
    pub program: &'a ProgramLocation,
    pub services: &'a [ServiceLink],
}

impl<P: Platform> TaskStart<'_, P> {
    pub(in crate::daemon) fn run(self) -> Result<u64, StartFailure> {
        let Self {
            daemon,
            connection,
            controller,
            message,
            program,
            services,
        } = self;
        let description = message.task;
        let id = daemon.tasks.next_id();
        let ProgramInstance {
            pid,
            transport,
            mut log,
            start,
            kill_callback,
        } = daemon
            .platform
            .launcher()
            .launch(id, program, &description, services)?;
        let scheduler = daemon.platform.scheduler();
        let mut reports = Provider::<Supervisor, _>::new(&transport, ChannelOptions::default());

        TaskReportHandler::new(Rc::downgrade(daemon), id).attach(&mut reports);
        reports.subscribe_close({
            let daemon = Rc::downgrade(daemon);

            move |_| {
                if let Some(daemon) = daemon.upgrade() {
                    daemon.services.begin_shutdown(id);
                }
            }
        });

        let reports = reports
            .listen()
            .expect("a new transport has no task channel")
            .into_channel();
        let bridge = Rc::new(ChannelBridge::new(transport, &message.relays));
        let controller = controller.filter(|_| !bridge.is_empty());

        if let Some(controller) = controller
            && let Err(error) = bridge.connect(controller, &scheduler)
        {
            kill_callback();

            return Err(StartFailure::Spawn {
                message: ChannelBridge::<P::Driver>::describe_error(error).to_owned(),
            });
        }

        daemon.tasks.insert(TaskEntry {
            info: TaskInfo {
                id,
                description,
                start_time: daemon.platform.now(),
                end_time: None,
                end: None,
                pid,
                toolchain_version: program.toolchain_version.clone(),
                service: None,
                has_controller: controller.is_some(),
                progress: None,
                state: None,
                output: None,
                log: Vec::new(),
            },
            kill_callback: Some(kill_callback),
            bridge,
            controller: controller.map(|_| connection),
            termination: None,
            log: TextTail::new(TaskEntry::<P::Driver>::LOG_LINES),
            reports: Some(reports),
            ready_sender: None,
            end_senders: Vec::new(),
        });

        let weak_daemon = Rc::downgrade(daemon);

        scheduler.spawn(Box::pin({
            let weak_daemon = Weak::clone(&weak_daemon);

            async move {
                while let Some(line) = log.next().await {
                    let Some(daemon) = weak_daemon.upgrade() else {
                        return;
                    };

                    daemon.tasks.record(id, TaskReport::Log(line));
                    daemon.publish(id);
                }
            }
        }));

        let end = start();

        scheduler.spawn(Box::pin(async move {
            let end = end.await;

            if let Some(daemon) = weak_daemon.upgrade() {
                daemon.finish(id, end);
            }
        }));

        Ok(id)
    }
}
