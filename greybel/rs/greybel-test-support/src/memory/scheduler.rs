use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use duplex_scheduler::{
    Clock, DeferredTask, LocalTask, ManualClock, ManualTimer, Scheduler, Sleep,
};

type Task = Box<dyn FnOnce()>;

/// Interval tasks never run.
#[derive(Clone, Default)]
pub struct ManualScheduler(Rc<State>);

#[derive(Default)]
struct State {
    tasks: RefCell<VecDeque<Task>>,
    clock: ManualClock,
}

impl ManualScheduler {
    pub fn run_task(&self) -> bool {
        let task = self.0.tasks.borrow_mut().pop_front();
        let Some(task) = task else {
            return false;
        };

        task();

        true
    }

    pub fn advance(&self, duration: Duration) {
        self.0.clock.advance(duration);
    }
}

impl Clock for ManualScheduler {
    fn now(&self) -> Duration {
        self.0.clock.now()
    }

    fn sleep(&self, delay: Duration) -> Sleep {
        Sleep::from_scheduler(self, delay)
    }
}

impl Scheduler for ManualScheduler {
    type Timer = ManualTimer;

    fn defer(&self, task: Task) {
        self.0.tasks.borrow_mut().push_back(task);
    }

    fn schedule_timeout(&self, delay: Duration, task: Task) -> ManualTimer {
        self.0.clock.schedule_timeout(delay, task)
    }

    fn schedule_interval(&self, _interval: Duration, _task: Box<dyn Fn()>) -> ManualTimer {
        ManualClock::create_idle_timer()
    }

    fn spawn(&self, task: LocalTask) {
        DeferredTask::spawn(self, task);
    }
}
