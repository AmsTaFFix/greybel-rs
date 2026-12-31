use std::cell::RefCell;
use std::collections::BTreeSet;
use std::future::{Future, pending};
use std::rc::Rc;

use futures_channel::oneshot;

#[derive(Clone, Default)]
pub(crate) struct TaskEndWatch(Rc<RefCell<TaskEndState>>);

#[derive(Default)]
struct TaskEndState {
    ends: BTreeSet<u64>,
    task: Option<u64>,
    has_ended: bool,
    waiters: Vec<oneshot::Sender<()>>,
}

impl TaskEndWatch {
    pub(crate) fn record(&self, id: u64) {
        let waiters = {
            let mut state = self.0.borrow_mut();

            match state.task {
                None => {
                    state.ends.insert(id);

                    return;
                }
                Some(task) if task == id => {
                    state.has_ended = true;

                    std::mem::take(&mut state.waiters)
                }
                Some(_) => return,
            }
        };

        for waiter in waiters {
            let _ = waiter.send(());
        }
    }

    pub(crate) fn select(&self, task: u64) {
        let mut state = self.0.borrow_mut();

        state.has_ended = state.ends.contains(&task);
        state.ends.clear();
        state.task = Some(task);
    }

    /// The daemon cannot report a task end after its connection closes.
    pub(crate) fn await_end(&self) -> impl Future<Output = ()> + 'static {
        let receiver = {
            let mut state = self.0.borrow_mut();

            (!state.has_ended).then(|| {
                let (sender, receiver) = oneshot::channel();

                state.waiters.push(sender);

                receiver
            })
        };

        async move {
            if let Some(receiver) = receiver
                && receiver.await.is_err()
            {
                pending::<()>().await;
            }
        }
    }
}
