mod screen_stdin;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io;
use std::time::Duration;

use greybel_io::{Echo, Key};
pub use screen_stdin::ScreenStdin;
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

use super::{KeyClockStart, KeyDeliveryLog, KeyPress, KeySchedule, PollKeyPress};

pub struct ProgramInput {
    lines: RefCell<VecDeque<String>>,
    keys: RefCell<VecDeque<KeyPress>>,
    poll_keys: Vec<PollKeyPress>,
    poll_number: Cell<u32>,
    start: Cell<Instant>,
    program_start: Cell<Option<Instant>>,
    is_clock_active: Cell<bool>,
    clock_start_text: Option<String>,
    has_key_schedule: bool,
    output_start: tokio::sync::Notify,
    requests: Option<mpsc::UnboundedSender<InputRequest>>,
    deliveries: RefCell<KeyDeliveryLog>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Line(Echo),
    Key,
}

#[derive(Debug, Clone)]
pub enum InputReply {
    Line(String),
    Key(Key),
}

#[derive(Debug)]
pub struct InputRequest {
    pub prompt: String,
    pub kind: InputKind,
    reply: oneshot::Sender<io::Result<InputReply>>,
}

impl InputRequest {
    pub fn respond(self, reply: InputReply) {
        let _ = self.reply.send(Ok(reply));
    }

    pub fn cancel(self) {
        let _ = self
            .reply
            .send(Err(ProgramInput::create_exhaustion_error()));
    }
}

impl ProgramInput {
    pub fn new(
        lines: Vec<String>,
        keys: KeySchedule,
        requests: Option<mpsc::UnboundedSender<InputRequest>>,
        is_game: bool,
    ) -> Self {
        Self {
            has_key_schedule: !keys.presses.is_empty() || !keys.poll_presses.is_empty(),
            deliveries: RefCell::new(KeyDeliveryLog::new(
                is_game,
                &keys.presses,
                keys.clock_start.clone(),
            )),
            lines: RefCell::new(lines.into()),
            keys: RefCell::new(keys.presses.into()),
            poll_keys: keys.poll_presses,
            poll_number: Cell::new(0),
            start: Cell::new(Instant::now()),
            program_start: Cell::new(None),
            is_clock_active: Cell::new(keys.clock_start == KeyClockStart::ProgramStart),
            clock_start_text: match keys.clock_start {
                KeyClockStart::OutputText(text) => Some(text),
                KeyClockStart::ProgramStart | KeyClockStart::FirstOutput => None,
            },
            output_start: tokio::sync::Notify::new(),
            requests,
        }
    }

    pub fn record_poll_key(&self, key: Key, is_press: bool, frame: Option<usize>) {
        self.deliveries.borrow_mut().record_poll(
            key,
            is_press,
            self.time_since_program_start(),
            self.poll_number.get(),
            frame,
        );
    }

    pub fn record_single_key_poll(&self, key: Option<Key>, is_press: bool, frame: Option<usize>) {
        if let Some(key) = key {
            self.deliveries.borrow_mut().mark_single_key_poll();
            self.record_poll_key(key, is_press, frame);
        }
    }

    pub fn record_read_key(&self, key: Key, frame: Option<usize>) {
        self.deliveries
            .borrow_mut()
            .record_read(key, self.time_since_program_start(), frame);
    }

    fn time_since_program_start(&self) -> Duration {
        self.program_start
            .get()
            .unwrap_or_else(|| self.start.get())
            .elapsed()
    }

    pub fn format_deliveries(&self) -> Option<String> {
        self.deliveries.borrow().format()
    }

    pub fn start_now(&self) {
        self.start.set(Instant::now());
    }

    pub fn start(&self) -> Instant {
        self.start.get()
    }

    /// Program execution starts after world and asset preparation.
    pub fn report_program_start(&self) {
        self.program_start.set(Some(Instant::now()));
        self.start_now();
    }

    pub fn program_start(&self) -> Option<Instant> {
        self.program_start.get()
    }

    pub fn start_clock_on_output(&self, terminal_text: impl FnOnce() -> Option<String>) {
        if self.is_clock_active.get() {
            return;
        }

        let Some(terminal_text) = terminal_text() else {
            return;
        };

        if let Some(text) = &self.clock_start_text
            && !terminal_text.contains(text.as_str())
        {
            return;
        }

        self.start_clock();
    }

    /// A frame that shows a terminal-extension scene is the program's first output, though it has no text.
    pub fn start_clock_on_scene(&self) {
        if self.is_clock_active.get() || self.clock_start_text.is_some() {
            return;
        }

        self.start_clock();
    }

    fn start_clock(&self) {
        self.is_clock_active.set(true);
        self.deliveries
            .borrow_mut()
            .start_clock(self.time_since_program_start());
        self.start_now();
        self.output_start.notify_waiters();
    }

    pub fn is_clock_active(&self) -> bool {
        self.is_clock_active.get()
    }

    pub fn describe_clock_failure(&self) -> Option<String> {
        if self.is_clock_active.get() || !self.has_key_schedule {
            return None;
        }

        Some(match &self.clock_start_text {
            Some(text) => format!(
                "No key was sent: the terminal never showed {text:?} (keys_from: output)."
            ),
            None => "No key was sent: the program never produced a first frame (keys_from: first_output)."
                .to_owned(),
        })
    }

    pub async fn await_clock_start(&self) {
        if !self.is_clock_active.get() {
            self.output_start.notified().await;
        }
    }

    pub fn add_lines(&self, lines: impl IntoIterator<Item = String>) {
        self.lines.borrow_mut().extend(lines);
    }

    /// A session key is due when an inactive key clock starts.
    pub fn press(&self, key: Key) {
        let time = if self.is_clock_active.get() {
            self.start.get().elapsed()
        } else {
            Duration::ZERO
        };
        let mut keys = self.keys.borrow_mut();
        let place = keys.partition_point(|press| press.time <= time);

        keys.insert(
            place,
            KeyPress {
                time,
                duration: Duration::ZERO,
                key,
            },
        );
    }

    pub fn next_line(&self) -> Option<String> {
        self.lines.borrow_mut().pop_front()
    }

    pub fn next_key(&self) -> Option<KeyPress> {
        self.keys.borrow_mut().pop_front()
    }

    pub fn read_poll_presses(&self) -> (u32, Vec<PollKeyPress>) {
        let poll = self.poll_number.get() + 1;

        self.poll_number.set(poll);

        let presses = self
            .poll_keys
            .iter()
            .filter(|press| press.contains(poll))
            .copied()
            .collect();

        (poll, presses)
    }

    pub fn drain_due_keys(&self, elapsed: Duration) -> Vec<KeyPress> {
        let mut keys = self.keys.borrow_mut();
        let mut presses = Vec::new();

        while keys.front().is_some_and(|press| press.time <= elapsed) {
            presses.extend(keys.pop_front());
        }

        presses
    }

    pub fn request(
        &self,
        prompt: &str,
        kind: InputKind,
    ) -> Option<oneshot::Receiver<io::Result<InputReply>>> {
        let requests = self.requests.as_ref()?;
        let (reply, response) = oneshot::channel();

        requests
            .send(InputRequest {
                prompt: prompt.to_owned(),
                kind,
                reply,
            })
            .ok()?;

        Some(response)
    }

    /// The error of a read past the input, which the program's input intrinsic turns into an empty line.
    pub fn create_exhaustion_error() -> io::Error {
        io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "The program reads more input than it was given.",
        )
    }
}
