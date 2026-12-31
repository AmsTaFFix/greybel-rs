use std::cell::RefCell;
use std::future::{Future, ready};
use std::io::{self, BufRead, IsTerminal, Write};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use greybel_io::{Echo, InputFuture, Key, KeyPoll, KeyRepeat, PrintOptions, Stdin, Stdout};
use tokio::sync::oneshot;

use crate::key_input::KeyInput;
use crate::keyboard::{Keyboard, Press, RawMode};

const INTERRUPT_EXIT_CODE: i32 = 130;
const MASK: &str = "*";
const UNMASK: &str = "\x08 \x08";

/// Each read runs on a dedicated thread so the event loop and protocol connections continue while the user types.
pub struct TerminalStdin {
    stdout: Rc<dyn Stdout>,
    reader: TerminalReader,
    key_repeat: RefCell<KeyRepeat>,
    start: Instant,
}

impl TerminalStdin {
    pub fn new(stdout: Rc<dyn Stdout>) -> Self {
        Self {
            stdout,
            reader: TerminalReader::default(),
            key_repeat: RefCell::default(),
            start: Instant::now(),
        }
    }

    #[must_use]
    pub fn with_key_release_delay(self, release_delay: Duration) -> Self {
        self.key_repeat.replace(KeyRepeat::new(release_delay));

        self
    }

    fn prompt(&self, prompt: &str) {
        if !prompt.is_empty() {
            self.stdout.print(prompt, PrintOptions::OPEN_LINE);
        }

        self.stdout.flush();
    }

    fn spawn_read<T: Send + 'static>(
        read: impl FnOnce() -> io::Result<T> + Send + 'static,
    ) -> impl Future<Output = io::Result<T>> {
        let (sender, receiver) = oneshot::channel();

        std::thread::spawn(move || {
            let _ = sender.send(read());
        });

        async move {
            receiver
                .await
                .unwrap_or_else(|_| Err(io::Error::other("the terminal read ended")))
        }
    }

    fn poll(&self) -> io::Result<Option<Key>> {
        if !io::stdin().is_terminal() {
            return Ok(None);
        }

        KeyInput::enter()?;

        let raw = self.reader.keyboard.enter_raw_mode()?;
        let press = RawMode::poll_latest()?;

        drop(raw);

        match press {
            Some(Press::Key(key)) => Ok(Some(key)),
            Some(Press::Interrupt) => TerminalReader::interrupt(),
            None => Ok(None),
        }
    }
}

#[derive(Clone, Default)]
struct TerminalReader {
    keyboard: Arc<Keyboard>,
}

impl TerminalReader {
    fn interrupt() -> ! {
        KeyInput::exit();

        let _ = io::stdout().flush();

        std::process::exit(INTERRUPT_EXIT_CODE)
    }

    fn read_canonical_line() -> io::Result<String> {
        let mut line = String::new();

        io::stdin().lock().read_line(&mut line)?;

        let len = line.trim_end_matches(['\r', '\n']).len();

        line.truncate(len);

        Ok(line)
    }

    fn read_line(&self, echo: Echo) -> io::Result<(String, bool)> {
        match echo {
            Echo::Masked | Echo::Hidden if io::stdin().is_terminal() => {
                self.read_raw_line(echo).map(|line| (line, true))
            }
            _ => Self::read_canonical_line().map(|line| (line, false)),
        }
    }

    fn read_key(&self) -> io::Result<Key> {
        if !io::stdin().is_terminal() {
            return Ok(Self::read_canonical_line()?
                .chars()
                .next()
                .map_or(Key::Enter, Key::Char));
        }

        let raw = self.keyboard.enter_raw_mode()?;
        let press = RawMode::read_press()?;

        drop(raw);

        match press {
            Press::Key(key) => Ok(key),
            Press::Interrupt => Self::interrupt(),
        }
    }

    fn read_raw_line(&self, echo: Echo) -> io::Result<String> {
        let masks_input = echo == Echo::Masked;
        let mut line = String::new();
        let raw = self.keyboard.enter_raw_mode()?;

        loop {
            match RawMode::read_press()? {
                Press::Key(Key::Enter) => break,
                Press::Key(Key::Char(char)) => {
                    line.push(char);
                    if masks_input {
                        Self::echo(MASK);
                    }
                }
                Press::Key(Key::Backspace) => {
                    if line.pop().is_some() && masks_input {
                        Self::echo(UNMASK);
                    }
                }
                Press::Key(_) => {}
                Press::Interrupt => {
                    drop(raw);
                    Self::interrupt();
                }
            }
        }

        drop(raw);

        Ok(line)
    }

    fn echo(text: &str) {
        let mut stdout = io::stdout();

        let _ = stdout.write_all(text.as_bytes());
        let _ = stdout.flush();
    }
}

impl Drop for TerminalStdin {
    fn drop(&mut self) {
        KeyInput::exit();
    }
}

impl Stdin for TerminalStdin {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String> {
        KeyInput::exit();
        self.prompt(prompt);

        let reader = self.reader.clone();
        let stdout = Rc::clone(&self.stdout);
        let read = Self::spawn_read(move || reader.read_line(echo));

        Box::pin(async move {
            let (line, is_raw_line) = read.await?;

            if is_raw_line {
                stdout.print("", PrintOptions::default());
            }

            Ok(line)
        })
    }

    fn read_key(&self, prompt: &str) -> InputFuture<Key> {
        self.prompt(prompt);

        let reader = self.reader.clone();

        Box::pin(Self::spawn_read(move || reader.read_key()))
    }

    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        Box::pin(ready(self.poll()))
    }

    fn try_read_keys(&self, _prompt: &str) -> InputFuture<KeyPoll> {
        let poll = self.poll().map(|key| {
            let presses: Vec<Key> = key.into_iter().collect();
            let mut key_repeat = self.key_repeat.borrow_mut();
            let time = self.start.elapsed();

            key_repeat.record_presses(&presses, time);

            KeyPoll {
                key,
                presses,
                active_keys: key_repeat.active_keys(time),
                repeat_keys: Some(key_repeat.repeat_keys(time)),
                release_delays: key_repeat.release_delays(time),
            }
        });

        Box::pin(ready(poll))
    }
}
