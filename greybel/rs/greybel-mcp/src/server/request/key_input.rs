use std::time::Duration;

use greybel_io::{Key, Side};
use greybel_project::LaunchTarget;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer};

use super::RequestError;
use crate::server::program::{KeyClockStart, KeyPress, KeySchedule, PollKeyPress};

/// What key press times count from; default `start`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KeyClock {
    /// The program's start.
    #[default]
    Start,
    /// The program's first visible output or scene `Show`.
    FirstOutput,
    /// `{"output": "Ready"}`: the first output after which the terminal shows this text, without rich-text tags.
    Output(String),
}

/// A key press for `poll_input` and any-key `user_input`.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyInput {
    /// Key name as `poll_input` returns it, such as `w`, `Space`, `Enter`, `UpArrow` or `F1`; see skill reference
    /// running.md for all names.
    pub key: String,
    /// Seconds after `keys_from` at which the key goes down; default 0.
    #[serde(default)]
    pub at_seconds: f64,
    /// Seconds the key stays down; default 0, a tap.
    #[serde(default)]
    pub duration_seconds: f64,
    /// Interval in seconds between repeated key presses until `until_seconds`; each lasts `duration_seconds`.
    pub repeat_seconds: Option<f64>,
    /// With `repeat_seconds`: the time of the last possible press, in seconds after `keys_from`.
    pub until_seconds: Option<f64>,
    /// Instead of a time: the number, from 1, of the keyboard-reading `poll_input` call that returns the key; simulated
    /// runs only.
    pub at_poll: Option<u32>,
    /// With `at_poll`: the number of consecutive reading polls that return the key; default 1.
    pub polls: Option<u32>,
}

impl KeyInput {
    const MIN_REPEAT_SECONDS: f64 = 0.01;
    const REPEAT_LIMIT: usize = 1000;

    pub fn deserialize_optional<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
    where
        D: Deserializer<'de>,
    {
        Option::<String>::deserialize(deserializer).map(|key| key.filter(|key| !key.is_empty()))
    }

    /// Grey Hack's polls aren't counted, so `at_poll` is refused for an in-game run.
    pub fn parse_key_presses(
        inputs: &[Self],
        target: LaunchTarget,
        clock: KeyClock,
    ) -> Result<KeySchedule, RequestError> {
        let mut schedule = KeySchedule {
            clock_start: match clock {
                KeyClock::Start => KeyClockStart::ProgramStart,
                KeyClock::FirstOutput => KeyClockStart::FirstOutput,
                KeyClock::Output(text) => KeyClockStart::OutputText(text),
            },
            ..KeySchedule::default()
        };

        for input in inputs {
            let key = Self::parse_key(&input.key)
                .ok_or_else(|| RequestError::UnknownKey(input.key.clone()))?;

            if input.at_poll.is_some() && matches!(target, LaunchTarget::Game { .. }) {
                return Err(RequestError::GameKeyPoll {
                    key: input.key.clone(),
                });
            }

            match input.at_poll {
                Some(first_poll) => schedule
                    .poll_presses
                    .push(input.create_poll_press(first_poll, key)?),
                None if input.polls.is_some() => return Err(input.create_poll_error()),
                None => input.append_presses(key, &mut schedule.presses)?,
            }
        }

        schedule.presses.sort_by_key(|press| press.time);

        Ok(schedule)
    }

    fn create_poll_press(&self, first_poll: u32, key: Key) -> Result<PollKeyPress, RequestError> {
        let poll_count = self.polls.unwrap_or(1);
        let has_time = self.at_seconds != 0.0
            || self.duration_seconds != 0.0
            || self.repeat_seconds.is_some()
            || self.until_seconds.is_some();

        if first_poll == 0 || poll_count == 0 || has_time {
            return Err(self.create_poll_error());
        }

        Ok(PollKeyPress {
            first_poll,
            poll_count,
            key,
        })
    }

    fn create_poll_error(&self) -> RequestError {
        RequestError::KeyPoll {
            key: self.key.clone(),
        }
    }

    fn append_presses(&self, key: Key, presses: &mut Vec<KeyPress>) -> Result<(), RequestError> {
        let duration = Self::to_duration(self.duration_seconds);
        let start = Self::to_duration(self.at_seconds);
        let repeat_error = || RequestError::KeyRepeat {
            key: self.key.clone(),
            limit: Self::REPEAT_LIMIT,
        };

        let (interval, end) = match (self.repeat_seconds, self.until_seconds) {
            (None, None) => {
                presses.push(KeyPress {
                    time: start,
                    duration,
                    key,
                });

                return Ok(());
            }
            (Some(repeat), Some(until))
                if repeat.is_finite()
                    && repeat >= Self::MIN_REPEAT_SECONDS
                    && until.is_finite() =>
            {
                (Duration::from_secs_f64(repeat), Self::to_duration(until))
            }
            _ => return Err(repeat_error()),
        };

        if end < start {
            return Err(repeat_error());
        }

        let count = usize::try_from(end.saturating_sub(start).as_nanos() / interval.as_nanos())
            .map_or(usize::MAX, |count| count.saturating_add(1));

        if count > Self::REPEAT_LIMIT {
            return Err(repeat_error());
        }

        presses.extend((0..count).map(|index| KeyPress {
            time: start + interval * u32::try_from(index).unwrap_or(u32::MAX),
            duration,
            key,
        }));

        Ok(())
    }

    fn to_duration(seconds: f64) -> Duration {
        Duration::from_secs_f64(if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        })
    }

    pub fn parse_key(name: &str) -> Option<Key> {
        let mut chars = name.chars();

        if let (Some(char), None) = (chars.next(), chars.next()) {
            return Some(Key::Char(char));
        }

        let key = match name {
            "Space" => Key::Char(' '),
            "Enter" => Key::Enter,
            "Escape" => Key::Escape,
            "Tab" => Key::Tab,
            "Backspace" => Key::Backspace,
            "Delete" => Key::Delete,
            "Insert" => Key::Insert,
            "Home" => Key::Home,
            "End" => Key::End,
            "PageUp" => Key::PageUp,
            "PageDown" => Key::PageDown,
            "UpArrow" => Key::Up,
            "DownArrow" => Key::Down,
            "LeftArrow" => Key::Left,
            "RightArrow" => Key::Right,
            "LeftShift" => Key::Shift(Side::Left),
            "RightShift" => Key::Shift(Side::Right),
            "LeftControl" => Key::Control(Side::Left),
            "RightControl" => Key::Control(Side::Right),
            "LeftAlt" => Key::Alt(Side::Left),
            "RightAlt" => Key::Alt(Side::Right),
            _ => {
                let number = name.strip_prefix('F')?.parse::<u8>().ok()?;

                return (1..=12).contains(&number).then_some(Key::F(number));
            }
        };

        Some(key)
    }

    pub fn format_key(key: Key) -> String {
        let name = match key {
            Key::Char(' ') => "Space",
            Key::Char(char) => return char.to_string(),
            Key::Enter => "Enter",
            Key::Escape => "Escape",
            Key::Tab => "Tab",
            Key::Backspace => "Backspace",
            Key::Delete => "Delete",
            Key::Insert => "Insert",
            Key::Home => "Home",
            Key::End => "End",
            Key::PageUp => "PageUp",
            Key::PageDown => "PageDown",
            Key::Up => "UpArrow",
            Key::Down => "DownArrow",
            Key::Left => "LeftArrow",
            Key::Right => "RightArrow",
            Key::F(number) => return format!("F{number}"),
            Key::Shift(side) => return format!("{}Shift", Self::format_side(side)),
            Key::Control(side) => return format!("{}Control", Self::format_side(side)),
            Key::Alt(side) => return format!("{}Alt", Self::format_side(side)),
        };

        name.to_owned()
    }

    const fn format_side(side: Side) -> &'static str {
        match side {
            Side::Left => "Left",
            Side::Right => "Right",
        }
    }
}
