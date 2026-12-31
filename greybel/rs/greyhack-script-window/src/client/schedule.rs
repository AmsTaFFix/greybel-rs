use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::client::WindowAction;

/// One action of a window event schedule: its action key, `value` for `change` and `submit`, and its time.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct WindowEventEntry {
    /// Types into input, password and textarea fields by id; the game sends no event for typing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<BTreeMap<String, ScheduleValue>>,
    /// Clicks the button with this id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub click: Option<String>,
    /// Sets the checkbox, dropdown or list with this id to `value`, an item's index for a dropdown or list; a checkbox
    /// without `value` toggles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<String>,
    /// Types `value`, if given, into the input or password field with this id, then submits it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submit: Option<String>,
    /// `true` closes the window with its title bar's close button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub close: Option<bool>,
    /// The value of `change` and `submit`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<ScheduleValue>,
    /// Seconds after `window_events_from`, by default the target window being shown; default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_seconds: Option<f64>,
    /// Instead of a time: just before the program's n-th read of its window events, from 1; simulated runs only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_wait: Option<u32>,
    /// The target window: the n-th window the program shows, from 1; the first by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u32>,
}

/// A value in a schedule: text, a number such as a list index, or a checkbox's `true`/`false`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum ScheduleValue {
    Text(String),
    Number(f64),
    Flag(bool),
}

/// What the `at_seconds` times of window events count from (MCP's `window_events_from`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WindowEventClock {
    /// The program's start.
    Start,
    /// The program's first output.
    FirstOutput,
    /// `{"output": "Ready"}`: the first output after which the terminal shows this text.
    Output(String),
    /// The target window being shown.
    #[default]
    Window,
    /// `{"window_text": "Ready"}`: the first time the target window's visible text, without tags, contains this text.
    WindowText(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EventMoment {
    /// After the clock's start.
    After(Duration),
    /// Before the program's n-th read of its window events.
    Read(u32),
}

/// A validated [`WindowEventEntry`].
#[derive(Debug, Clone, PartialEq)]
pub struct WindowEvent {
    pub action: WindowAction,
    pub moment: EventMoment,
    /// The n-th window the program shows, from 1.
    pub window: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WindowSchedule {
    pub events: Vec<WindowEvent>,
}

/// A schedule entry that isn't one action with one moment; `index` counts from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleError {
    pub index: usize,
    pub reason: String,
}

impl ScheduleValue {
    /// The value as the window takes it: integral numbers without a fraction, flags as 1 and 0.
    #[must_use]
    pub fn to_text(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            #[expect(
                clippy::cast_possible_truncation,
                reason = "integral values within i64 are written without a fraction"
            )]
            Self::Number(number)
                if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 =>
            {
                (*number as i64).to_string()
            }
            Self::Number(number) => number.to_string(),
            Self::Flag(flag) => u8::from(*flag).to_string(),
        }
    }
}

impl WindowEventEntry {
    /// One action with one moment.
    pub fn parse(&self) -> Result<WindowEvent, String> {
        let action = self.parse_action()?;
        let moment = match (self.at_seconds, self.at_wait) {
            (Some(_), Some(_)) => return Err("has both `at_seconds` and `at_wait`".to_owned()),
            (_, Some(0)) => return Err("`at_wait` counts from 1".to_owned()),
            (_, Some(read)) => EventMoment::Read(read),
            (Some(seconds), None) if !seconds.is_finite() || seconds < 0.0 => {
                return Err(format!("`at_seconds` {seconds} isn't a time"));
            }
            (seconds, None) => EventMoment::After(Duration::from_secs_f64(seconds.unwrap_or(0.0))),
        };
        let window = match self.window {
            Some(0) => return Err("`window` counts from 1".to_owned()),
            window => window.unwrap_or(1),
        };

        Ok(WindowEvent {
            action,
            moment,
            window,
        })
    }

    fn parse_action(&self) -> Result<WindowAction, String> {
        let keys = [
            self.set.is_some(),
            self.click.is_some(),
            self.change.is_some(),
            self.submit.is_some(),
            self.close.is_some(),
        ];

        if keys.iter().filter(|is_set| **is_set).count() != 1 {
            return Err(
                "needs exactly one of `set`, `click`, `change`, `submit` and `close`".to_owned(),
            );
        }

        let value = self.value.as_ref().map(ScheduleValue::to_text);

        if value.is_some() && self.change.is_none() && self.submit.is_none() {
            return Err("`value` belongs to `change` and `submit`".to_owned());
        }

        if let Some(values) = &self.set {
            return Ok(WindowAction::Set {
                values: values
                    .iter()
                    .map(|(id, value)| (id.clone(), value.to_text()))
                    .collect(),
            });
        }

        if let Some(id) = &self.click {
            return Ok(WindowAction::Click { id: id.clone() });
        }

        if let Some(id) = &self.change {
            return Ok(WindowAction::Change {
                id: id.clone(),
                value,
            });
        }

        if let Some(id) = &self.submit {
            return Ok(WindowAction::Submit {
                id: id.clone(),
                value,
            });
        }

        match self.close {
            Some(true) => Ok(WindowAction::Close),
            _ => Err("`close` is `true` or absent".to_owned()),
        }
    }
}

impl WindowSchedule {
    /// Checks every entry; the first error names the entry.
    pub fn parse(entries: &[WindowEventEntry]) -> Result<Self, ScheduleError> {
        let events = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                entry.parse().map_err(|reason| ScheduleError {
                    index: index + 1,
                    reason,
                })
            })
            .collect::<Result<_, _>>()?;

        Ok(Self { events })
    }

    pub fn from_json(json: &str) -> Result<Self, ScheduleError> {
        let entries: Vec<WindowEventEntry> =
            serde_json::from_str(json).map_err(|error| ScheduleError {
                index: 0,
                reason: error.to_string(),
            })?;

        Self::parse(&entries)
    }

    /// Whether an event waits for the program's reads, which only simulated runs count.
    #[must_use]
    pub fn has_reads(&self) -> bool {
        self.events
            .iter()
            .any(|event| matches!(event.moment, EventMoment::Read(_)))
    }
}

impl fmt::Display for WindowEvent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.action {
            WindowAction::Set { values } => {
                let ids: Vec<&str> = values.iter().map(|(id, _)| id.as_str()).collect();

                write!(formatter, "set {}", ids.join(", "))
            }
            WindowAction::Click { id } => write!(formatter, "click {id}"),
            WindowAction::Change { id, value: None } => write!(formatter, "change {id}"),
            WindowAction::Change {
                id,
                value: Some(value),
            } => write!(formatter, "change {id} to {value:?}"),
            WindowAction::Submit { id, value: None } => write!(formatter, "submit {id}"),
            WindowAction::Submit {
                id,
                value: Some(value),
            } => write!(formatter, "submit {id} with {value:?}"),
            WindowAction::Close => write!(formatter, "close"),
        }
    }
}

impl fmt::Display for ScheduleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.index {
            0 => write!(
                formatter,
                "the window events aren't a JSON list: {}",
                self.reason
            ),
            index => write!(formatter, "window event {index} {}", self.reason),
        }
    }
}

impl std::error::Error for ScheduleError {}
