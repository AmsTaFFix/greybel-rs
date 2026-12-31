use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use greybel_io::{Echo, InputFuture, Key, KeyPoll, PrintOptions, Stdin};

use super::{InputKind, InputReply, ProgramInput};
use crate::server::program::KeyPress;
use crate::server::program::screen::ScreenCapture;

pub struct ScreenStdin {
    pub screen: Rc<RefCell<ScreenCapture>>,
    pub input: Rc<ProgramInput>,
    pub down_key: RefCell<Option<KeyPress>>,
    /// The active keys for terminal-extension snapshots, oldest press first.
    pub active_keys: RefCell<Vec<ActiveKey>>,
}

#[derive(Debug, Clone, Copy)]
pub struct ActiveKey {
    key: Key,
    release: KeyRelease,
}

#[derive(Debug, Clone, Copy)]
enum KeyRelease {
    Time(Duration),
    Poll(u32),
}

impl ActiveKey {
    fn is_down(&self, elapsed_time: Duration, poll: u32) -> bool {
        match self.release {
            KeyRelease::Time(time) => time > elapsed_time,
            KeyRelease::Poll(last_poll) => last_poll >= poll,
        }
    }
}

impl ScreenStdin {
    fn print_prompt(&self, prompt: &str) {
        self.screen
            .borrow_mut()
            .print(prompt, None, PrintOptions::OPEN_LINE);
        self.input
            .start_clock_on_output(|| self.screen.borrow().text.clock_text());
    }

    fn format_echo(line: &str, echo: Echo) -> String {
        match echo {
            Echo::Visible => line.to_owned(),
            Echo::Masked => "*".repeat(line.chars().count()),
            Echo::Hidden => String::new(),
        }
    }

    /// Grey Hack tracks one key without key capture and several with it. Both modes retain active keys when capture
    /// starts. An `at_poll` key goes down at its first poll and up after its last.
    fn poll(&self) -> KeyPoll {
        if !self.input.is_clock_active() {
            return KeyPoll::default();
        }

        let elapsed_time = self.input.start().elapsed();
        let mut down_key = self.down_key.borrow_mut();
        let mut active_presses = self.active_keys.borrow_mut();
        let (poll, poll_presses) = self.input.read_poll_presses();
        let poll_key = poll_presses.last().map(|press| press.key);
        let first_poll_presses = poll_presses.iter().filter(|press| press.first_poll == poll);
        let mut presses: Vec<Key> = first_poll_presses.clone().map(|press| press.key).collect();
        let due_presses = self.input.drain_due_keys(elapsed_time);

        if let Some(press) = due_presses.last() {
            *down_key = Some(*press);
        }

        let key = poll_key.or_else(|| {
            due_presses
                .last()
                .copied()
                .or_else(|| down_key.filter(|press| press.time + press.duration > elapsed_time))
                .map(|press| press.key)
        });

        let new_keys = first_poll_presses
            .map(|press| ActiveKey {
                key: press.key,
                release: KeyRelease::Poll(press.last_poll()),
            })
            .chain(due_presses.iter().map(|press| ActiveKey {
                key: press.key,
                release: KeyRelease::Time(press.time + press.duration),
            }));

        for new_key in new_keys {
            active_presses.retain(|active| active.key != new_key.key);
            active_presses.push(new_key);
        }

        active_presses.retain(|active| active.is_down(elapsed_time, poll));

        for press in &poll_presses {
            if !active_presses.iter().any(|active| active.key == press.key) {
                active_presses.push(ActiveKey {
                    key: press.key,
                    release: KeyRelease::Poll(press.last_poll()),
                });
            }
        }

        presses.extend(due_presses.iter().map(|press| press.key));

        KeyPoll {
            key,
            presses,
            active_keys: active_presses.iter().map(|press| press.key).collect(),
            repeat_keys: None,
            release_delays: Vec::new(),
        }
    }
}

impl Stdin for ScreenStdin {
    fn read_line(&self, prompt: &str, echo: Echo) -> InputFuture<String> {
        self.print_prompt(prompt);

        if let Some(line) = self.input.next_line() {
            self.screen
                .borrow_mut()
                .print_echo(&Self::format_echo(&line, echo));

            return Box::pin(std::future::ready(Ok(line)));
        }

        let Some(response) = self.input.request(prompt, InputKind::Line(echo)) else {
            return Box::pin(std::future::ready(Err(
                ProgramInput::create_exhaustion_error(),
            )));
        };
        let screen = Rc::clone(&self.screen);

        Box::pin(async move {
            let line = match response
                .await
                .unwrap_or_else(|_| Err(ProgramInput::create_exhaustion_error()))?
            {
                InputReply::Line(line) => line,
                InputReply::Key(Key::Char(char)) => char.to_string(),
                InputReply::Key(_) => String::new(),
            };

            screen
                .borrow_mut()
                .print_echo(&Self::format_echo(&line, echo));

            Ok(line)
        })
    }

    fn read_key(&self, prompt: &str) -> InputFuture<Key> {
        self.print_prompt(prompt);

        if let Some(press) = self.input.next_key() {
            let input = Rc::clone(&self.input);
            let screen = Rc::clone(&self.screen);

            return Box::pin(async move {
                input.await_clock_start().await;
                tokio::time::sleep_until(input.start() + press.time).await;
                input.record_read_key(press.key, screen.borrow().frames.latest_number());

                Ok(press.key)
            });
        }

        if let Some(line) = self.input.next_line() {
            let key = line.chars().next().map_or(Key::Enter, Key::Char);

            return Box::pin(std::future::ready(Ok(key)));
        }

        let Some(response) = self.input.request(prompt, InputKind::Key) else {
            return Box::pin(std::future::ready(Err(
                ProgramInput::create_exhaustion_error(),
            )));
        };

        Box::pin(async move {
            match response
                .await
                .unwrap_or_else(|_| Err(ProgramInput::create_exhaustion_error()))?
            {
                InputReply::Key(key) => Ok(key),
                InputReply::Line(line) => Ok(line.chars().next().map_or(Key::Enter, Key::Char)),
            }
        })
    }

    fn try_read_keys(&self, _prompt: &str) -> InputFuture<KeyPoll> {
        let poll = self.poll();
        let frame = self.screen.borrow().frames.latest_number();

        for key in &poll.presses {
            self.input.record_poll_key(*key, true, frame);
        }

        for key in &poll.active_keys {
            self.input.record_poll_key(*key, false, frame);
        }

        Box::pin(std::future::ready(Ok(poll)))
    }

    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        let poll = self.poll();
        let is_press = poll.key.is_some_and(|key| poll.presses.contains(&key));

        self.input.record_single_key_poll(
            poll.key,
            is_press,
            self.screen.borrow().frames.latest_number(),
        );

        Box::pin(std::future::ready(Ok(poll.key)))
    }
}
