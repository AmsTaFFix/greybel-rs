use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use duplex_scheduler::{Clock as _, Scheduler as _};
use duplex_transport::Driver;
use futures_channel::oneshot;

use super::super::bridge::ChannelBridge;
use super::super::platform::ProgramEnd;
use super::super::service::ServiceIdentity;
use super::super::{Daemon, Platform};
use super::{TaskEntry, TaskReport};
use crate::protocol::host::TaskSummary;
use crate::protocol::server::{AttachFailure, TaskEnd, TaskFailure, TaskInfo, TaskOverview};
use crate::protocol::supervisor;

pub(in crate::daemon) struct TaskTable<D: Driver> {
    entries: RefCell<BTreeMap<u64, TaskEntry<D>>>,
    next_id: Cell<u64>,
    end_waiters: RefCell<Vec<oneshot::Sender<()>>>,
}

impl<D: Driver> Default for TaskTable<D> {
    fn default() -> Self {
        Self {
            entries: RefCell::default(),
            next_id: Cell::new(0),
            end_waiters: RefCell::default(),
        }
    }
}

impl<D: Driver> TaskTable<D> {
    const HISTORY: usize = 50;
    const STOP_GRACE: Duration = Duration::from_secs(3);

    pub(super) fn next_id(&self) -> u64 {
        self.next_id.get() + 1
    }

    pub(super) fn insert(&self, entry: TaskEntry<D>) {
        self.next_id.set(entry.info.id);
        self.entries.borrow_mut().insert(entry.info.id, entry);
    }

    pub(in crate::daemon) fn find_info(&self, id: u64) -> Option<TaskInfo> {
        self.entries
            .borrow()
            .get(&id)
            .map(|entry| entry.info.clone())
    }

    pub(in crate::daemon) fn find_controller(&self, id: u64) -> Option<u64> {
        self.entries
            .borrow()
            .get(&id)
            .and_then(|entry| entry.controller)
    }

    pub(in crate::daemon) fn list(&self) -> Vec<TaskOverview> {
        let entries = self.entries.borrow();
        let mut tasks: Vec<TaskOverview> = entries
            .values()
            .rev()
            .filter(|entry| entry.info.end.is_none())
            .map(|entry| entry.info.to_overview())
            .collect();

        tasks.extend(
            entries
                .values()
                .rev()
                .filter(|entry| entry.info.end.is_some())
                .map(|entry| entry.info.to_overview()),
        );

        tasks
    }

    pub(in crate::daemon) fn active_programs(&self) -> Vec<TaskSummary> {
        self.entries
            .borrow()
            .values()
            .filter(|entry| entry.info.end.is_none() && entry.info.service.is_none())
            .map(|entry| TaskSummary {
                id: entry.info.id,
                title: entry.info.description.title.clone(),
            })
            .collect()
    }

    pub(in crate::daemon) fn active_ids(&self) -> Vec<u64> {
        self.entries
            .borrow()
            .iter()
            .filter(|(_, entry)| entry.info.end.is_none())
            .map(|(id, _)| *id)
            .collect()
    }

    pub(in crate::daemon) fn create_idle_event(&self) -> oneshot::Receiver<()> {
        let (sender, receiver) = oneshot::channel();

        if self.has_active_tasks() {
            self.end_waiters.borrow_mut().push(sender);
        } else {
            let _ = sender.send(());
        }

        receiver
    }

    pub(in crate::daemon) fn create_end_event(&self, id: u64) -> oneshot::Receiver<()> {
        let (sender, receiver) = oneshot::channel();

        match self.entries.borrow_mut().get_mut(&id) {
            Some(entry) if entry.info.end.is_none() => entry.end_senders.push(sender),
            _ => {
                let _ = sender.send(());
            }
        }

        receiver
    }

    /// `false` means refusal or no response through the task connection.
    pub(in crate::daemon) fn retain_service(
        &self,
        id: u64,
    ) -> impl Future<Output = bool> + 'static {
        let request = self
            .entries
            .borrow()
            .get(&id)
            .and_then(|entry| entry.reports.as_ref())
            .and_then(|reports| reports.send(&supervisor::Retain {}).ok());

        async move {
            match request {
                Some(request) => request.await.unwrap_or(false),
                None => false,
            }
        }
    }

    pub(in crate::daemon) fn release_service(&self, id: u64) {
        if let Some(reports) = self
            .entries
            .borrow()
            .get(&id)
            .and_then(|entry| entry.reports.as_ref())
        {
            let _ = reports.send(&supervisor::Release {});
        }
    }

    pub(in crate::daemon) fn has_active_tasks(&self) -> bool {
        self.entries
            .borrow()
            .values()
            .any(|entry| entry.info.end.is_none())
    }

    pub(in crate::daemon) fn release_controller(&self, id: u64) -> Option<bool> {
        let mut entries = self.entries.borrow_mut();
        let entry = entries
            .get_mut(&id)
            .filter(|entry| entry.info.end.is_none())?;

        entry.bridge.release();

        entry.controller = None;
        entry.info.has_controller = false;

        Some(entry.info.description.detached)
    }

    pub(in crate::daemon) fn claim(
        &self,
        id: u64,
        connection: u64,
    ) -> Result<(Option<u64>, Rc<ChannelBridge<D>>), AttachFailure> {
        let mut entries = self.entries.borrow_mut();
        let entry = entries.get_mut(&id).ok_or(AttachFailure::UnknownTask)?;

        if entry.info.end.is_some() {
            return Err(AttachFailure::Inactive);
        }

        if entry.bridge.is_empty() {
            return Err(AttachFailure::NoRelay);
        }

        let bridge = Rc::clone(&entry.bridge);
        let previous_controller = entry.controller.replace(connection);

        entry.info.has_controller = true;

        Ok((
            previous_controller.filter(|previous_controller| *previous_controller != connection),
            bridge,
        ))
    }

    pub(in crate::daemon) fn detach(&self, id: u64, connection: u64) -> Result<(), TaskFailure> {
        let mut entries = self.entries.borrow_mut();
        let entry = Self::find_active_entry(&mut entries, id)?;

        if entry.controller != Some(connection) {
            return Err(TaskFailure::NoControl);
        }

        entry.bridge.release();

        entry.controller = None;
        entry.info.has_controller = false;
        entry.info.description.detached = true;

        Ok(())
    }

    pub(in crate::daemon) fn stop<P: Platform<Driver = D>>(
        &self,
        daemon: &Rc<Daemon<P>>,
        id: u64,
        reason: &str,
    ) -> Result<(), TaskFailure> {
        let mut entries = self.entries.borrow_mut();
        let entry = Self::find_active_entry(&mut entries, id)?;

        entry.termination = Some(reason.to_owned());

        let is_graceful_stop = daemon.platform.launcher().has_graceful_stop()
            && entry.reports.as_ref().is_some_and(|reports| {
                reports.connection().is_some() && reports.send(&supervisor::Stop {}).is_ok()
            });

        if !is_graceful_stop {
            if let Some(kill) = entry.kill_callback.take() {
                kill();
            }

            return Ok(());
        }

        let weak_daemon = Rc::downgrade(daemon);
        let scheduler = daemon.platform.scheduler();
        let sleep = scheduler.sleep(Self::STOP_GRACE);

        scheduler.spawn(Box::pin(async move {
            sleep.await;

            if let Some(daemon) = weak_daemon.upgrade() {
                daemon.tasks.kill(id);
            }
        }));

        Ok(())
    }

    fn kill(&self, id: u64) {
        let kill = self
            .entries
            .borrow_mut()
            .get_mut(&id)
            .and_then(|entry| entry.kill_callback.take());

        if let Some(kill) = kill {
            kill();
        }
    }

    pub(in crate::daemon) fn kill_all(&self) {
        let kill_callbacks: Vec<Box<dyn FnOnce()>> = self
            .entries
            .borrow_mut()
            .values_mut()
            .filter_map(|entry| {
                entry
                    .termination
                    .get_or_insert_with(|| "the daemon stopped".to_owned());

                entry.kill_callback.take()
            })
            .collect();

        for kill in kill_callbacks {
            kill();
        }
    }

    pub(in crate::daemon) fn finish(&self, id: u64, end: ProgramEnd, time: u64) -> Option<u64> {
        let mut entries = self.entries.borrow_mut();
        let entry = entries.get_mut(&id)?;

        entry.info.end = Some(match (&entry.termination, end) {
            (Some(reason), _) => TaskEnd::Termination {
                reason: reason.clone(),
            },
            (None, ProgramEnd::Exit { code }) => TaskEnd::Exit { code },
            (None, ProgramEnd::Failure { message }) => TaskEnd::Failure { message },
        });
        entry.info.end_time = Some(time);
        entry.info.pid = None;
        entry.info.has_controller = false;
        entry.kill_callback = None;

        entry.bridge.release();

        entry.reports = None;
        entry.ready_sender = None;

        for sender in entry.end_senders.drain(..) {
            let _ = sender.send(());
        }

        let controller = entry.controller.take();

        Self::trim(&mut entries);

        let is_idle = entries.values().all(|entry| entry.info.end.is_some());

        drop(entries);

        if is_idle {
            for waiter in self.end_waiters.take() {
                let _ = waiter.send(());
            }
        }

        controller
    }

    pub(in crate::daemon) fn record(&self, id: u64, report: TaskReport) {
        let mut entries = self.entries.borrow_mut();
        let Some(entry) = entries
            .get_mut(&id)
            .filter(|entry| entry.info.end.is_none())
        else {
            return;
        };

        match report {
            TaskReport::Progress(progress) => entry.info.progress = Some(progress),
            TaskReport::State(text) => entry.info.state = Some(text),
            TaskReport::Output(text) => entry.info.output = Some(text),
            TaskReport::Log(text) => {
                entry.log.push(text);
                entry.info.log = entry.log.lines();
            }
            TaskReport::Ready(endpoint) => {
                if let Some(ready_sender) = entry.ready_sender.take() {
                    let _ = ready_sender.send(endpoint);
                }
            }
        }
    }

    fn find_active_entry(
        entries: &mut BTreeMap<u64, TaskEntry<D>>,
        id: u64,
    ) -> Result<&mut TaskEntry<D>, TaskFailure> {
        let entry = entries.get_mut(&id).ok_or(TaskFailure::UnknownTask)?;

        if entry.info.end.is_some() {
            return Err(TaskFailure::Inactive);
        }

        Ok(entry)
    }

    fn trim(entries: &mut BTreeMap<u64, TaskEntry<D>>) {
        let inactive_ids: Vec<u64> = entries
            .iter()
            .filter(|(_, entry)| entry.info.end.is_some())
            .map(|(id, _)| *id)
            .collect();

        for id in inactive_ids
            .iter()
            .take(inactive_ids.len().saturating_sub(Self::HISTORY))
        {
            entries.remove(id);
        }
    }

    pub(in crate::daemon) fn create_ready_receiver(
        &self,
        id: u64,
        key: &ServiceIdentity,
    ) -> oneshot::Receiver<Option<String>> {
        let (sender, receiver) = oneshot::channel();

        if let Some(entry) = self.entries.borrow_mut().get_mut(&id) {
            entry.ready_sender = Some(sender);
            entry.info.service = Some(key.key().clone());
        }

        receiver
    }

    pub(in crate::daemon) fn format_log_text(&self, id: u64) -> String {
        self.entries
            .borrow()
            .get(&id)
            .filter(|entry| !entry.info.log.is_empty())
            .map(|entry| format!(": {}", entry.info.log.join("; ")))
            .unwrap_or_default()
    }

    pub(in crate::daemon) fn toolchain_versions(&self) -> Vec<String> {
        self.entries
            .borrow()
            .values()
            .filter(|entry| entry.info.end.is_none())
            .filter_map(|entry| entry.info.toolchain_version.clone())
            .collect()
    }
}
