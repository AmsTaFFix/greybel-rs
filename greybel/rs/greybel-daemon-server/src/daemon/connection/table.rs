use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use duplex_channel::{Channel, CloseFuture};
use duplex_transport::Transport;

use super::super::Platform;
use super::super::bridge::ChannelBridge;
use super::super::service::ServiceIdentity;
use crate::protocol::host::Host;
use crate::protocol::server::{Server, Workspace};

struct ConnectionEntry<P: Platform> {
    channel: Channel<Server, P::Driver>,
    transport: Transport<P::Driver>,
    is_task_watcher: bool,
    workspaces: Vec<Workspace>,
    task: Option<u64>,
    service_bridges: Vec<Rc<ChannelBridge<P::Driver>>>,
    /// Shared-service retentions expire on `ConnectService` or connection closure.
    service_retentions: Vec<(ServiceIdentity, u64)>,
}

/// Independent of the connection's daemon protocol version.
struct HostEntry<P: Platform> {
    channel: Channel<Host, P::Driver>,
    /// Retains the connection while its daemon-protocol channel is refused.
    _transport: Transport<P::Driver>,
}

pub(in crate::daemon) struct ConnectionRemoval {
    pub(in crate::daemon) task: Option<u64>,
    pub(in crate::daemon) service_retentions: Vec<u64>,
}

pub(in crate::daemon) struct ConnectionTable<P: Platform> {
    entries: RefCell<BTreeMap<u64, ConnectionEntry<P>>>,
    hosts: RefCell<BTreeMap<u64, HostEntry<P>>>,
    next_id: Cell<u64>,
}

impl<P: Platform> Default for ConnectionTable<P> {
    fn default() -> Self {
        Self {
            entries: RefCell::default(),
            hosts: RefCell::default(),
            next_id: Cell::new(1),
        }
    }
}

impl<P: Platform> ConnectionTable<P> {
    pub(in crate::daemon) fn reserve_id(&self) -> u64 {
        let id = self.next_id.get();

        self.next_id.set(id + 1);

        id
    }

    pub(in crate::daemon) fn add(
        &self,
        id: u64,
        transport: Transport<P::Driver>,
        channel: Channel<Server, P::Driver>,
        host: Channel<Host, P::Driver>,
    ) {
        self.hosts.borrow_mut().insert(
            id,
            HostEntry {
                channel: host,
                _transport: transport.clone(),
            },
        );
        self.entries.borrow_mut().insert(
            id,
            ConnectionEntry {
                channel,
                transport,
                is_task_watcher: false,
                workspaces: Vec::new(),
                task: None,
                service_bridges: Vec::new(),
                service_retentions: Vec::new(),
            },
        );
    }

    pub(in crate::daemon) fn remove_host(&self, id: u64) {
        self.hosts.borrow_mut().remove(&id);
    }

    pub(in crate::daemon) fn remove(&self, id: u64) -> Option<ConnectionRemoval> {
        let entry = self.entries.borrow_mut().remove(&id)?;

        for bridge in &entry.service_bridges {
            bridge.release();
        }

        Some(ConnectionRemoval {
            task: entry.task,
            service_retentions: entry
                .service_retentions
                .into_iter()
                .map(|(_, task)| task)
                .collect(),
        })
    }

    pub(in crate::daemon) fn is_empty(&self) -> bool {
        self.entries.borrow().is_empty() && self.hosts.borrow().is_empty()
    }

    pub(in crate::daemon) fn find_transport(&self, id: u64) -> Option<Transport<P::Driver>> {
        self.entries
            .borrow()
            .get(&id)
            .map(|entry| entry.transport.clone())
    }

    pub(in crate::daemon) fn find_task(&self, id: u64) -> Option<u64> {
        self.entries.borrow().get(&id).and_then(|entry| entry.task)
    }

    pub(in crate::daemon) fn set_task(&self, id: u64, task: Option<u64>) {
        if let Some(entry) = self.entries.borrow_mut().get_mut(&id) {
            entry.task = task;
        }
    }

    pub(in crate::daemon) fn release_task(&self, id: u64, task: u64) {
        if let Some(entry) = self.entries.borrow_mut().get_mut(&id)
            && entry.task == Some(task)
        {
            entry.task = None;
        }
    }

    pub(in crate::daemon) fn add_service_bridge(
        &self,
        id: u64,
        bridge: Rc<ChannelBridge<P::Driver>>,
    ) {
        match self.entries.borrow_mut().get_mut(&id) {
            Some(entry) => entry.service_bridges.push(bridge),
            None => bridge.release(),
        }
    }

    pub(in crate::daemon) fn add_service_retention(
        &self,
        id: u64,
        key: &ServiceIdentity,
        task: u64,
    ) -> bool {
        match self.entries.borrow_mut().get_mut(&id) {
            Some(entry) => {
                entry.service_retentions.push((key.clone(), task));

                true
            }
            None => false,
        }
    }

    pub(in crate::daemon) fn take_service_retention(
        &self,
        id: u64,
        key: &ServiceIdentity,
    ) -> Option<u64> {
        let mut entries = self.entries.borrow_mut();
        let retentions = &mut entries.get_mut(&id)?.service_retentions;
        let index = retentions
            .iter()
            .position(|(retention_key, _)| retention_key == key)?;

        Some(retentions.remove(index).1)
    }

    pub(in crate::daemon) fn watch(&self, id: u64) {
        if let Some(entry) = self.entries.borrow_mut().get_mut(&id) {
            entry.is_task_watcher = true;
        }
    }

    pub(in crate::daemon) fn watchers(&self) -> Vec<Channel<Server, P::Driver>> {
        self.entries
            .borrow()
            .values()
            .filter(|entry| entry.is_task_watcher)
            .map(|entry| entry.channel.clone())
            .collect()
    }

    pub(in crate::daemon) fn open_workspace(&self, id: u64, workspace: Workspace) {
        if let Some(entry) = self.entries.borrow_mut().get_mut(&id) {
            entry
                .workspaces
                .retain(|open_workspace| open_workspace.folder != workspace.folder);
            entry.workspaces.push(workspace);
        }
    }

    pub(in crate::daemon) fn workspaces(&self) -> Vec<Workspace> {
        self.entries
            .borrow()
            .values()
            .flat_map(|entry| entry.workspaces.iter().cloned())
            .collect()
    }

    pub(in crate::daemon) fn find_host_close_event(&self, id: u64) -> Option<CloseFuture> {
        self.hosts
            .borrow()
            .get(&id)
            .map(|entry| entry.channel.close_event())
    }
}
