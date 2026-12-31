use std::cell::RefCell;
use std::collections::BTreeMap;

use futures_channel::oneshot;

use super::identity::ServiceIdentity;
use crate::protocol::server::{ServiceInfo, StartFailure};

type ServiceResult = Result<ServiceInfo, StartFailure>;

#[derive(Default)]
pub(super) struct ServiceTable {
    entries: RefCell<BTreeMap<ServiceIdentity, ServiceState>>,
}

enum ServiceState {
    Start(Vec<oneshot::Sender<ServiceResult>>),
    Active(ServiceInfo),
    /// The entry remains until program exit to prevent a second program for the same key.
    Shutdown {
        task: u64,
    },
}

pub(super) enum ServiceClaim {
    Active(ServiceInfo),
    Wait(oneshot::Receiver<ServiceResult>),
    Shutdown(u64),
    Start,
}

impl ServiceTable {
    pub(super) fn claim(&self, key: &ServiceIdentity) -> ServiceClaim {
        let mut entries = self.entries.borrow_mut();

        match entries.get_mut(key) {
            Some(ServiceState::Active(info)) => ServiceClaim::Active(info.clone()),
            Some(ServiceState::Shutdown { task }) => ServiceClaim::Shutdown(*task),
            Some(ServiceState::Start(waiters)) => {
                let (sender, receiver) = oneshot::channel();

                waiters.push(sender);

                ServiceClaim::Wait(receiver)
            }
            None => {
                entries.insert(key.clone(), ServiceState::Start(Vec::new()));

                ServiceClaim::Start
            }
        }
    }

    pub(super) fn settle(&self, key: &ServiceIdentity, result: &ServiceResult) {
        let mut entries = self.entries.borrow_mut();
        let state = match result {
            Ok(info) => entries.insert(key.clone(), ServiceState::Active(info.clone())),
            Err(_) => entries.remove(key),
        };

        if let Some(ServiceState::Start(waiters)) = state {
            for waiter in waiters {
                let _ = waiter.send(result.clone());
            }
        }
    }

    pub(super) fn find_active_service(&self, key: &ServiceIdentity) -> Option<ServiceInfo> {
        match self.entries.borrow().get(key) {
            Some(ServiceState::Active(info)) => Some(info.clone()),
            _ => None,
        }
    }

    pub(super) fn find_task(&self, key: &ServiceIdentity) -> Option<u64> {
        match self.entries.borrow().get(key)? {
            ServiceState::Active(info) => Some(info.task),
            ServiceState::Shutdown { task } => Some(*task),
            ServiceState::Start(_) => None,
        }
    }

    pub(super) fn begin_shutdown(&self, task: u64) {
        for state in self.entries.borrow_mut().values_mut() {
            if matches!(state, ServiceState::Active(info) if info.task == task) {
                *state = ServiceState::Shutdown { task };
            }
        }
    }

    pub(super) fn remove_task_service(&self, task: u64) {
        self.entries.borrow_mut().retain(|_, state| match state {
            ServiceState::Active(info) => info.task != task,
            ServiceState::Shutdown {
                task: shutdown_task,
            } => *shutdown_task != task,
            ServiceState::Start(_) => true,
        });
    }
}

#[cfg(test)]
#[path = "tests/table.rs"]
mod tests;
