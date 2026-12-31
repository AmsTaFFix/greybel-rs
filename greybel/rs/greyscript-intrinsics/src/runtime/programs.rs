use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::rc::Rc;
use std::time::Duration;

use duplex_channel::NextNotification;
use greybel_interpreter::Stdout;
use tokio::sync::Notify;

use crate::game::print_line;
use crate::protocol::{
    ProgramEnd, ProgramId, ProgramPrint, ProgramPrintRef, ProgramRouter, ProgramThrottle,
};

#[derive(Default)]
pub(super) struct ProgramTable {
    ends: RefCell<HashSet<u32>>,
    outputs: RefCell<HashMap<u32, Rc<dyn Stdout>>>,
    pauses: RefCell<HashMap<u32, u32>>,
    notice_count: Cell<u64>,
    notice_notify: Notify,
}

impl ProgramTable {
    fn count_notice(&self) {
        self.notice_count.set(self.notice_count.get() + 1);
        self.notice_notify.notify_waiters();
    }

    pub(super) fn notice_count(&self) -> u64 {
        self.notice_count.get()
    }

    pub(super) fn wait_for_notice(
        self: &Rc<Self>,
        count: u64,
    ) -> impl Future<Output = ()> + 'static {
        let programs = Rc::clone(self);

        async move {
            loop {
                let notification = programs.notice_notify.notified();
                let mut notification = std::pin::pin!(notification);

                notification.as_mut().enable();

                if programs.notice_count.get() > count {
                    return;
                }

                notification.await;
            }
        }
    }

    pub(super) fn take_pause(
        &self,
        programs: impl IntoIterator<Item = ProgramId>,
    ) -> Option<Duration> {
        let mut pauses = self.pauses.borrow_mut();

        programs
            .into_iter()
            .filter_map(|program| pauses.remove(&program.id))
            .max()
            .map(|milliseconds| Duration::from_millis(u64::from(milliseconds)))
    }

    pub(super) fn has_ended(&self, program: ProgramId) -> bool {
        self.ends.borrow().contains(&program.id)
    }

    pub(super) fn register_output(&self, program: ProgramId, stdout: Rc<dyn Stdout>) {
        self.outputs.borrow_mut().insert(program.id, stdout);
    }

    pub(super) fn deregister(&self, program: ProgramId) {
        self.ends.borrow_mut().remove(&program.id);
        self.outputs.borrow_mut().remove(&program.id);
        self.pauses.borrow_mut().remove(&program.id);
    }
}

impl ProgramRouter for Rc<ProgramTable> {
    fn handle_program_end(&self, message: ProgramEnd, _next: NextNotification<ProgramEnd>) {
        self.ends.borrow_mut().insert(message.program.id);
        self.count_notice();
    }

    fn handle_program_print(
        &self,
        message: ProgramPrintRef<'_>,
        _next: NextNotification<ProgramPrint>,
    ) {
        let output = self.outputs.borrow().get(&message.program.id).cloned();

        if let Some(output) = output {
            print_line(output.as_ref(), &message.line.into_owned());
        }
    }

    fn handle_program_throttle(
        &self,
        message: ProgramThrottle,
        _next: NextNotification<ProgramThrottle>,
    ) {
        let mut pauses = self.pauses.borrow_mut();
        let pause = pauses.entry(message.program.id).or_default();

        *pause = (*pause).max(message.milliseconds);
        drop(pauses);
        self.count_notice();
    }
}
