use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use duplex_scheduler::{Clock, Sleep};
use greybel_io::{BufferedStdout, Output, PrintOptions, Screen, Stdout, TerminalUpdate};

#[derive(Default)]
pub struct BatchRecorder {
    batches: RefCell<Vec<Vec<Output>>>,
    updates: RefCell<Vec<Option<TerminalUpdate>>>,
}

impl Screen for BatchRecorder {
    fn show(&self, batch: &[Output]) {
        self.show_batch(batch, Some(&TerminalUpdate::default()));
    }

    fn show_batch(&self, batch: &[Output], update: Option<&TerminalUpdate>) {
        self.batches.borrow_mut().push(batch.to_vec());
        self.updates.borrow_mut().push(update.cloned());
    }
}

#[derive(Clone, Default)]
pub struct ManualClock(Rc<Cell<Duration>>);

impl ManualClock {
    pub fn advance(&self, by: Duration) {
        self.0.set(self.0.get() + by);
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Duration {
        self.0.get()
    }

    fn sleep(&self, _delay: Duration) -> Sleep {
        Sleep::ready()
    }
}

pub fn create_stdout() -> (BufferedStdout<BatchRecorder, ManualClock>, ManualClock) {
    let time = ManualClock::default();

    (
        BufferedStdout::new(BatchRecorder::default(), time.clone()),
        time,
    )
}

pub fn print(stdout: &impl Stdout, text: &str) {
    stdout.print(text, PrintOptions::default());
}

pub fn batches(stdout: &BufferedStdout<BatchRecorder, ManualClock>) -> Vec<Vec<Output>> {
    stdout.screen().batches.borrow().clone()
}

pub fn read_work_times(
    stdout: &BufferedStdout<BatchRecorder, ManualClock>,
) -> Vec<Option<Duration>> {
    read_updates(stdout)
        .iter()
        .map(|update| {
            update
                .as_ref()
                .and_then(|update| update.work_microseconds)
                .map(Duration::from_micros)
        })
        .collect()
}

pub fn read_updates(
    stdout: &BufferedStdout<BatchRecorder, ManualClock>,
) -> Vec<Option<TerminalUpdate>> {
    stdout.screen().updates.borrow().clone()
}
