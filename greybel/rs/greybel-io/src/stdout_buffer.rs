use std::cell::{Cell, RefCell};
use std::mem;
use std::time::Duration;

use duplex_scheduler::Clock;
use greybel_terminal_extension::TransactionResult;

use crate::schema::{Output, PrintOptions, TerminalUpdate};
use crate::screen::Screen;
use crate::stdout::Stdout;

pub const DEFAULT_INTERVAL: Duration = Duration::from_millis(16);
pub const DEFAULT_CAPACITY: usize = 64 * 1024;

#[derive(Debug, Clone, Copy)]
enum WorkSource {
    Clock,
    Game(Option<Duration>),
}

pub struct BufferedStdout<S: Screen, W: Clock> {
    screen: S,
    clock: W,
    queue: RefCell<Vec<Output>>,
    queued_bytes: Cell<usize>,
    print_batch_info: Cell<Option<(usize, bool)>>,
    last_batch: Cell<Option<Duration>>,
    work_time: Cell<Duration>,
    work_start: Cell<Option<Duration>>,
    work_source: Cell<WorkSource>,
    has_open_update: Cell<bool>,
    interval: Duration,
    capacity: usize,
}

impl<S: Screen, W: Clock> BufferedStdout<S, W> {
    pub fn new(screen: S, clock: W) -> Self {
        let work_start = clock.now();

        Self {
            screen,
            clock,
            queue: RefCell::new(Vec::new()),
            queued_bytes: Cell::new(0),
            print_batch_info: Cell::new(None),
            last_batch: Cell::new(None),
            work_time: Cell::new(Duration::ZERO),
            work_start: Cell::new(Some(work_start)),
            work_source: Cell::new(WorkSource::Clock),
            has_open_update: Cell::new(false),
            interval: DEFAULT_INTERVAL,
            capacity: DEFAULT_CAPACITY,
        }
    }

    #[must_use]
    pub fn with_interval(mut self, interval: Duration) -> Self {
        self.interval = interval;

        self
    }

    #[must_use]
    pub fn with_capacity(mut self, capacity: usize) -> Self {
        self.capacity = capacity;

        self
    }

    pub fn screen(&self) -> &S {
        &self.screen
    }

    fn push(&self, output: Output) {
        if let Output::Print { text, .. } = &output {
            self.queued_bytes.set(self.queued_bytes.get() + text.len());
        }

        self.queue.borrow_mut().push(output);
        if self.queued_bytes.get() >= self.capacity || self.is_due() {
            self.flush();
        }
    }

    fn take_work_time(&self) -> Option<Duration> {
        if let WorkSource::Game(work) = self.work_source.get() {
            self.work_source.set(WorkSource::Game(None));

            return work;
        }

        let now = self.clock.now();
        let open_work_time = self
            .work_start
            .get()
            .map_or(Duration::ZERO, |start| now.saturating_sub(start));

        if self.work_start.get().is_some() {
            self.work_start.set(Some(now));
        }

        Some(self.work_time.take() + open_work_time)
    }

    /// Without `update`, the batch continues the open terminal update.
    fn send(&self, update: Option<TerminalUpdate>) {
        let batch = mem::take(&mut *self.queue.borrow_mut());

        let Some(mut update) = update else {
            if !batch.is_empty() {
                self.queued_bytes.set(0);
                self.screen.show_batch(&batch, None);
                self.has_open_update.set(true);
                self.last_batch.set(Some(self.clock.now()));
            }

            return;
        };

        if batch.is_empty() && update.game_frame.is_none() && !self.has_open_update.get() {
            return;
        }

        self.queued_bytes.set(0);

        if let Some((prints, is_replacement)) = self.print_batch_info.take()
            && update.prints.is_none()
        {
            update.prints = Some(u32::try_from(prints).unwrap_or(u32::MAX));
            update.replacement = Some(is_replacement);
        }

        let work_time = self.take_work_time();

        if update.work_microseconds.is_none() {
            update.work_microseconds =
                work_time.map(|time| u64::try_from(time.as_micros()).unwrap_or(u64::MAX));
        }

        self.screen.show_batch(&batch, Some(&update));
        self.has_open_update.set(false);
        self.last_batch.set(Some(self.clock.now()));
    }

    fn is_due(&self) -> bool {
        self.last_batch
            .get()
            .is_none_or(|at| self.clock.now().saturating_sub(at) >= self.interval)
    }
}

impl<S: Screen + Default, W: Clock + Default> Default for BufferedStdout<S, W> {
    fn default() -> Self {
        Self::new(S::default(), W::default())
    }
}

impl<S: Screen, W: Clock> Stdout for BufferedStdout<S, W> {
    fn print(&self, text: &str, options: PrintOptions) {
        self.push(Output::Print {
            text: text.to_owned(),
            options,
            original: None,
        });
    }

    fn print_revision(&self, text: &str, original: &str, options: PrintOptions) {
        self.push(Output::Print {
            text: text.to_owned(),
            options,
            original: Some(original.to_owned()),
        });
    }

    fn print_batch(&self, lines: &[String], original: Option<&str>, is_replacement: bool) {
        if is_replacement {
            self.clear();
        }

        self.print_batch_info
            .set(Some((lines.len(), is_replacement)));
        self.push(Output::Print {
            text: lines.join("\n"),
            options: PrintOptions::default(),
            original: original.map(str::to_owned),
        });
        self.flush();
    }

    // Retain queued output before Clear so its command lines execute before the clear.
    fn clear(&self) {
        if self.is_due() {
            self.flush();
        }

        self.queue.borrow_mut().push(Output::Clear);
    }

    fn flush(&self) {
        match self.work_source.get() {
            WorkSource::Clock => self.send(Some(TerminalUpdate::default())),
            WorkSource::Game(_) => self.send(None),
        }
    }

    fn end_update(&self, update: TerminalUpdate) {
        self.send(Some(update));
    }

    fn flush_if_due(&self) {
        if self.is_due() {
            self.flush();
        }
    }

    fn report_output_limit(&self, excess_units: usize) {
        self.screen.report_output_limit(excess_units);
    }

    fn report_transaction(&self, result: &TransactionResult) {
        self.screen.report_transaction(result);
    }

    fn has_output_batch(&self) -> bool {
        self.last_batch.get().is_some()
    }

    fn start_wait(&self) {
        if let Some(start) = self.work_start.take() {
            self.work_time
                .set(self.work_time.get() + self.clock.now().saturating_sub(start));
        }
    }

    fn finish_wait(&self) {
        if self.work_start.get().is_none() {
            self.work_start.set(Some(self.clock.now()));
        }
    }

    fn use_game_frames(&self) {
        self.work_source.set(WorkSource::Game(None));
    }

    fn report_work(&self, work: Duration) {
        if let WorkSource::Game(total) = self.work_source.get() {
            self.work_source
                .set(WorkSource::Game(Some(total.unwrap_or_default() + work)));
        }
    }
}

impl<S: Screen, W: Clock> Drop for BufferedStdout<S, W> {
    fn drop(&mut self) {
        self.flush();
    }
}
