use std::fmt::Write as _;
use std::time::Duration;

use greybel_io::Key;

use super::{KeyClockStart, KeyPress};
use crate::server::request::KeyInput;

struct KeyDelivery {
    key: Key,
    time: Duration,
    last_time: Duration,
    first_poll: Option<u32>,
    last_poll: Option<u32>,
    frame: Option<usize>,
}

/// A scheduled key that `poll_input` stopped returning early without key capture, because another key went down
/// while it was down.
struct KeyReplacement {
    key: Key,
    other_key: Key,
    time: Duration,
}

/// In the simulator a poll is a keyboard-reading `poll_input` call; in Grey Hack the
/// runtime sends keys to the game's terminal every 20 ms and the game doesn't report which calls read them, so the
/// listing gives the times each key was sent.
pub struct KeyDeliveryLog {
    deliveries: Vec<KeyDelivery>,
    is_game: bool,
    replacements: Vec<KeyReplacement>,
    has_single_key_poll: bool,
    clock: KeyClockStart,
    /// Program time at which `clock` started.
    clock_start: Duration,
}

impl KeyDeliveryLog {
    const LIMIT: usize = 40;
    const REPLACEMENT_LIMIT: usize = 5;

    /// Without key capture `poll_input` tracks one key, as Grey Hack's terminal does: a key that goes down releases
    /// the one that is down, which isn't pressed again.
    pub fn new(is_game: bool, presses: &[KeyPress], clock: KeyClockStart) -> Self {
        let mut replacements = Vec::new();

        for (index, press) in presses.iter().enumerate() {
            let release = press.time + press.duration;
            let other = presses
                .iter()
                .skip(index + 1)
                .find(|other| other.time > press.time && other.key != press.key);

            if let Some(other) = other.filter(|other| other.time < release) {
                replacements.push(KeyReplacement {
                    key: press.key,
                    other_key: other.key,
                    time: other.time,
                });
            }
        }

        Self {
            deliveries: Vec::new(),
            is_game,
            replacements,
            has_single_key_poll: false,
            clock,
            clock_start: Duration::ZERO,
        }
    }

    pub const fn mark_single_key_poll(&mut self) {
        self.has_single_key_poll = true;
    }

    pub const fn start_clock(&mut self, time: Duration) {
        self.clock_start = time;
    }

    /// A key that remains down extends its previous delivery, even when other keys were read in between.
    pub fn record_poll(
        &mut self,
        key: Key,
        is_press: bool,
        time: Duration,
        poll: u32,
        frame: Option<usize>,
    ) {
        let delivery = self.deliveries.iter_mut().rev().find(|delivery| {
            delivery.key == key
                && delivery
                    .last_poll
                    .is_some_and(|last_poll| last_poll + 1 >= poll)
        });

        if !is_press && let Some(delivery) = delivery {
            delivery.last_poll = Some(poll);
            delivery.last_time = time;

            return;
        }

        self.deliveries.push(KeyDelivery {
            key,
            time,
            last_time: time,
            first_poll: Some(poll),
            last_poll: Some(poll),
            frame,
        });
    }

    pub fn record_read(&mut self, key: Key, time: Duration, frame: Option<usize>) {
        self.deliveries.push(KeyDelivery {
            key,
            time,
            last_time: time,
            first_poll: None,
            last_poll: None,
            frame,
        });
    }

    pub fn format(&self) -> Option<String> {
        if self.deliveries.is_empty() {
            return None;
        }

        let mut text = if self.is_game {
            "Keys sent to Grey Hack"
        } else {
            "Keys read by the program"
        }
        .to_owned();

        text.push_str(", in seconds since the program started");

        let clock_start = self.clock_start.as_secs_f64();

        match &self.clock {
            KeyClockStart::ProgramStart => {}
            KeyClockStart::FirstOutput => {
                let _ = write!(
                    text,
                    " (`keys` count from the first output, which came at {clock_start:.2} s)"
                );
            }
            KeyClockStart::OutputText(output) => {
                let _ = write!(
                    text,
                    " (`keys` count from the output {output:?}, which came at {clock_start:.2} s)"
                );
            }
        }

        text.push(':');

        for delivery in self.deliveries.iter().take(Self::LIMIT) {
            let is_poll = delivery.first_poll.is_some();
            let is_game_poll = self.is_game && is_poll;

            let _ = write!(text, "\n  {}", Self::format_key(delivery.key, is_poll));

            if is_game_poll && delivery.last_time > delivery.time {
                let _ = write!(
                    text,
                    " from {:.2} s to {:.2} s",
                    delivery.time.as_secs_f64(),
                    delivery.last_time.as_secs_f64()
                );
            } else {
                let _ = write!(text, " at {:.2} s", delivery.time.as_secs_f64());
            }

            if let Some(frame) = delivery.frame {
                let _ = write!(text, " (frame {frame})");
            }

            match (delivery.first_poll, delivery.last_poll) {
                _ if is_game_poll => {}
                (Some(first), Some(last)) if first == last => {
                    let _ = write!(text, ", poll {first}");
                }
                (Some(first), Some(last)) => {
                    let _ = write!(text, ", polls {first} to {last}");
                }
                _ => text.push_str(", any-key input"),
            }
        }

        if self.deliveries.len() > Self::LIMIT {
            let _ = write!(
                text,
                "\n  ... and {} more",
                self.deliveries.len() - Self::LIMIT
            );
        }

        if self.has_single_key_poll && !self.replacements.is_empty() {
            text.push_str(
                "\nWithout key capture (`greybel.init`), `poll_input` gets the keys of `keys` one at a time: a key that \
                 goes down releases the key that is down, which isn't pressed again.",
            );

            for replacement in self.replacements.iter().take(Self::REPLACEMENT_LIMIT) {
                let _ = write!(
                    text,
                    "\n  {} went up at {:.2} s when {} went down",
                    Self::format_key(replacement.key, true),
                    (self.clock_start + replacement.time).as_secs_f64(),
                    Self::format_key(replacement.other_key, true)
                );
            }

            if self.replacements.len() > Self::REPLACEMENT_LIMIT {
                let _ = write!(
                    text,
                    "\n  ... and {} more",
                    self.replacements.len() - Self::REPLACEMENT_LIMIT
                );
            }
        }

        Some(text)
    }

    fn format_key(key: Key, is_poll: bool) -> String {
        let name = KeyInput::format_key(key);
        let value = match key {
            Key::Char(char) => char.to_string(),
            Key::Enter if !is_poll => String::new(),
            Key::Shift(_) | Key::Control(_) | Key::Alt(_) if is_poll => String::new(),
            _ => name.clone(),
        };

        if value == name {
            format!("{value:?}")
        } else {
            format!("{value:?} ({name})")
        }
    }
}
