use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use greybel_interpreter::{Clock, FromVm, PrintOptions, Stdout, Vm};

use super::game::Game;
use super::gui::Gui;

const SEND_INTERVAL: Duration = Duration::from_millis(200);
/// Grey Hack runs the script thread in `RunUntilDone(0.01, ...)` slices.
const SLICE_TIME: Duration = Duration::from_millis(10);
const MAX_CHARACTERS: usize = 160_000;

pub struct TerminalOutput {
    stdout: Rc<dyn Stdout>,
    clock: Rc<dyn Clock>,
    batch: RefCell<Batch>,
    gui: Gui,
    has_output_backlog: Cell<bool>,
    slice_start: Cell<Duration>,
}

struct Batch {
    lines: Vec<String>,
    is_replacement: bool,
    last_send: Duration,
}

impl TerminalOutput {
    #[must_use]
    pub fn new(stdout: Rc<dyn Stdout>, clock: Rc<dyn Clock>) -> Self {
        let last_send = clock.now();

        Self {
            stdout,
            clock,
            batch: RefCell::new(Batch {
                lines: Vec::new(),
                is_replacement: false,
                last_send,
            }),
            gui: Gui::new(),
            has_output_backlog: Cell::new(false),
            slice_start: Cell::new(last_send),
        }
    }

    pub(crate) fn gui(&self) -> &Gui {
        &self.gui
    }

    /// Grey Hack `SendPendingPrint`: flush GUI ops before lines; the 200 ms rate limit delays both.
    pub fn send(&self) {
        let has_backlog = self.gui.flush(self.clock.now());

        self.has_output_backlog.set(has_backlog);

        if !has_backlog {
            self.send_lines();
        }
    }

    /// Debugger stops bypass the GUI rate limit.
    pub fn send_now(&self) {
        self.gui.flush_now(self.clock.now());
        self.has_output_backlog.set(false);
        self.send_lines();
    }

    /// Replacing output flushes prior lines after the GUI rate limit.
    pub(crate) fn find_replacement_pause(&self) -> Option<Duration> {
        if self.batch.borrow().is_replacement {
            return None;
        }

        self.gui.find_flush_pause(self.clock.now())
    }

    fn send_lines(&self) {
        let mut batch = self.batch.borrow_mut();

        if batch.lines.is_empty() {
            return;
        }

        let lines = std::mem::take(&mut batch.lines);
        let is_replacement = batch.is_replacement;

        batch.is_replacement = false;
        drop(batch);

        self.stdout.print_batch(&lines, None, is_replacement);
    }

    /// Grey Hack's script thread spaces GUI updates before sending output.
    pub async fn send_after_pause(&self) {
        if let Some(pause) = self.gui.find_flush_pause(self.clock.now()) {
            self.clock.sleep(pause).await;
        }

        self.send();
    }

    /// Grey Hack sends output between slices.
    pub(crate) fn end_slice_if_due(&self) {
        let now = self.clock.now();

        if now.saturating_sub(self.slice_start.get()) >= SLICE_TIME {
            self.send_on_time();
            self.slice_start.set(now);
        }
    }

    fn send_on_time(&self) {
        let now = self.clock.now();
        let is_due = self.has_output_backlog.get()
            || now.saturating_sub(self.batch.borrow().last_send) > SEND_INTERVAL;

        if is_due {
            self.send();
            self.batch.borrow_mut().last_send = now;
        }
    }
}

impl Stdout for TerminalOutput {
    /// Grey Hack `HelperScript.AddOutput` only queues the line.
    fn print(&self, text: &str, options: PrintOptions) {
        self.end_slice_if_due();

        if options.replace && !self.batch.borrow().is_replacement {
            self.send();
            self.batch.borrow_mut().is_replacement = true;
        }

        let mut batch = self.batch.borrow_mut();

        batch.lines.push(text.to_owned());

        let mut characters: usize = batch
            .lines
            .iter()
            .map(|line| line.encode_utf16().count())
            .sum();
        let total = characters;

        while characters > MAX_CHARACTERS && !batch.lines.is_empty() {
            let excess = characters - MAX_CHARACTERS;
            let first = &mut batch.lines[0];
            let length = first.encode_utf16().count();

            if length > excess {
                let mut units = 0;
                let cut = first
                    .char_indices()
                    .find_map(|(index, character)| {
                        let start = units;

                        units += character.len_utf16();

                        (start >= excess).then_some((index, start))
                    })
                    .unwrap_or((first.len(), length));

                first.drain(..cut.0);
                characters -= cut.1;
            } else {
                characters -= length;
                batch.lines.remove(0);
            }
        }

        drop(batch);

        let excess_units = total - characters;

        if excess_units > 0 {
            self.stdout.report_output_limit(excess_units);
        }
    }

    fn clear(&self) {
        self.batch.borrow_mut().lines.clear();
        self.stdout.clear();
    }

    fn flush(&self) {
        self.stdout.flush();
    }

    fn flush_if_due(&self) {
        self.send_on_time();
        self.stdout.flush_if_due();
    }

    fn pause(&self) -> Option<Duration> {
        if !self.has_output_backlog.get() {
            return None;
        }

        self.gui.find_flush_pause(self.clock.now())
    }

    fn has_output_batch(&self) -> bool {
        self.stdout.has_output_batch()
    }

    fn start_wait(&self) {
        self.stdout.start_wait();
    }

    fn finish_wait(&self) {
        self.end_slice_if_due();
        self.stdout.finish_wait();
    }

    fn use_game_frames(&self) {
        self.stdout.use_game_frames();
    }

    fn report_work(&self, work: std::time::Duration) {
        self.stdout.report_work(work);
    }
}

pub(crate) struct Terminal {
    output: Option<Rc<TerminalOutput>>,
    screen: Rc<dyn Stdout>,
}

impl Terminal {
    pub(crate) fn send(&self) {
        if let Some(output) = &self.output {
            output.send();
        }
    }

    pub(crate) async fn send_after_pause(&self) {
        if let Some(output) = &self.output {
            output.send_after_pause().await;
        }
    }

    pub(crate) fn show(&self, text: &str) {
        self.screen.print(text, PrintOptions::default());
    }
}

impl FromVm for Terminal {
    fn from_vm(vm: &Vm) -> Self {
        let output = vm.host_data::<Game>().map(|game| Rc::clone(&game.output));
        let screen = output.as_ref().map_or_else(
            || Rc::clone(vm.stdout()),
            |output| Rc::clone(&output.stdout),
        );

        Self { output, screen }
    }
}

pub(crate) fn send_output(vm: &Vm) {
    Terminal::from_vm(vm).send();
}

#[cfg(test)]
#[path = "tests/terminal.rs"]
mod tests;
