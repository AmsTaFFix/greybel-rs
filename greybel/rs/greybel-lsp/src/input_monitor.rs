use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gen_lsp_types as lsp;
use rustc_hash::FxHashSet;
use serde::Deserialize;

use crate::message::{Message, Notification, RequestId};

/// Lets a transport thread report read-ahead messages and cancellations during request processing.
#[derive(Debug, Clone, Default)]
pub struct InputMonitor {
    state: Arc<InputState>,
}

#[derive(Debug, Default)]
struct InputState {
    cancellation_ids: Mutex<FxHashSet<RequestId>>,
    read_ahead_count: AtomicUsize,
}

impl InputMonitor {
    pub fn observe(&self, message: &Message) {
        self.state.read_ahead_count.fetch_add(1, Ordering::SeqCst);
        self.record_cancellation(message);
    }

    pub(crate) fn accept(&self, message: &Message) {
        let read_ahead_count = &self.state.read_ahead_count;
        let mut count = read_ahead_count.load(Ordering::SeqCst);

        while count > 0 {
            match read_ahead_count.compare_exchange_weak(
                count,
                count - 1,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => break,
                Err(current) => count = current,
            }
        }

        self.record_cancellation(message);
    }

    pub(crate) fn has_read_ahead_input(&self) -> bool {
        self.state.read_ahead_count.load(Ordering::SeqCst) > 0
    }

    pub(crate) fn has_cancellation(&self, id: &RequestId) -> bool {
        self.cancellation_ids().contains(id)
    }

    /// A cancellation follows its request, so the server has responded to the request by the time it receives the
    /// cancellation.
    pub(crate) fn forget(&self, id: &RequestId) {
        self.cancellation_ids().remove(id);
    }

    pub(crate) fn cancellation_id(notification: &Notification) -> Option<RequestId> {
        if !notification.is::<lsp::CancelNotification>() {
            return None;
        }

        RequestId::deserialize(&notification.params["id"]).ok()
    }

    fn record_cancellation(&self, message: &Message) {
        if let Message::Notification(notification) = message
            && let Some(id) = Self::cancellation_id(notification)
        {
            self.cancellation_ids().insert(id);
        }
    }

    fn cancellation_ids(&self) -> MutexGuard<'_, FxHashSet<RequestId>> {
        self.state
            .cancellation_ids
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
