use std::fmt::Write;

use crate::client::{EventMoment, WindowEvent, WindowEventClock, WindowSchedule};
use crate::error::Refusal;
use crate::host::WindowHost;
use crate::model::ScriptWindow;

/// Applies a [`WindowSchedule`] to a [`WindowHost`]. Times are milliseconds since the program started.
#[derive(Debug, Clone)]
pub struct ScheduleDriver {
    entries: Vec<Entry>,
    clock: WindowEventClock,
    /// When the terminal clocks (`first_output`, `output`) started.
    output_start: Option<u64>,
    /// When each window the program showed appeared, in order.
    show_times: Vec<u64>,
    /// When each window the program showed first had the text of `window_text`, by its place.
    text_times: Vec<Option<u64>>,
    read_count: u32,
    records: Vec<ActionRecord>,
}

#[derive(Debug, Clone)]
struct Entry {
    /// From 1.
    index: usize,
    event: WindowEvent,
    is_complete: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionRecord {
    /// The event's place in the schedule, from 1.
    pub index: usize,
    pub time: u64,
    pub event: WindowEvent,
    /// The open window's id (the `window` of its ops), if one was open.
    pub window: Option<i32>,
    pub outcome: ActionOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionOutcome {
    Success,
    /// The window's client rules refused it, as a player couldn't do it.
    Refusal(Refusal),
    /// The event is for the `target`-th window shown, which isn't the open one.
    OtherWindow {
        target: u32,
    },
}

impl ScheduleDriver {
    #[must_use]
    pub fn new(schedule: &WindowSchedule, clock: WindowEventClock) -> Self {
        Self {
            entries: schedule
                .events
                .iter()
                .enumerate()
                .map(|(position, event)| Entry {
                    index: position + 1,
                    event: event.clone(),
                    is_complete: false,
                })
                .collect(),
            clock,
            output_start: None,
            show_times: Vec::new(),
            text_times: Vec::new(),
            read_count: 0,
            records: Vec::new(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub const fn read_count(&self) -> u32 {
        self.read_count
    }

    #[must_use]
    pub fn records(&self) -> &[ActionRecord] {
        &self.records
    }

    /// The terminal changed: `text` is its visible text without tags, `None` while the program has shown no output.
    pub fn observe_output(&mut self, text: Option<&str>, time: u64) {
        if self.output_start.is_some() {
            return;
        }

        let is_start = match (&self.clock, text) {
            (WindowEventClock::FirstOutput, Some(_)) => true,
            (WindowEventClock::Output(target_text), Some(text)) => {
                text.contains(target_text.as_str())
            }
            _ => false,
        };

        if is_start {
            self.output_start = Some(time);
        }
    }

    /// The terminal showed a terminal-extension scene, a first output without text.
    pub fn observe_scene(&mut self, time: u64) {
        if self.output_start.is_none() && self.clock == WindowEventClock::FirstOutput {
            self.output_start = Some(time);
        }
    }

    /// `WindowText` uses the open window's first matching text.
    pub fn observe(&mut self, host: &WindowHost) {
        self.show_times = host.history().filter_map(ScriptWindow::show_time).collect();
        self.text_times.resize(self.show_times.len(), None);

        if let WindowEventClock::WindowText(target_text) = &self.clock
            && let Some(ordinal) = Self::find_open_ordinal(host)
            && let Some(time) = self.text_times.get_mut(ordinal as usize - 1)
            && time.is_none()
            && host
                .window()
                .is_some_and(|window| window.visible_text().contains(target_text.as_str()))
        {
            *time = Some(host.time());
        }
    }

    /// When the next timed event is due, if its clock started.
    #[must_use]
    pub fn next_due(&self) -> Option<u64> {
        self.entries
            .iter()
            .filter(|entry| !entry.is_complete)
            .filter_map(|entry| self.find_due(entry))
            .min()
    }

    /// Performs the timed events due at `time`, earliest first. Returns whether any was performed or refused.
    pub fn perform_due(&mut self, host: &mut WindowHost, time: u64) -> bool {
        let mut has_action = false;

        while let Some(position) = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| !entry.is_complete)
            .filter_map(|(position, entry)| Some((self.find_due(entry)?, position)))
            .filter(|(due, _)| *due <= time)
            .min()
            .map(|(_, position)| position)
        {
            self.perform(position, host, time);
            has_action = true;
        }

        has_action
    }

    /// The program reads its window events for the `count`-th time (`wait_event`, or `poll_event` past its 100 ms
    /// interval): performs the events of this read and of earlier ones the page didn't see. Returns whether any was
    /// performed or refused.
    pub fn read(&mut self, host: &mut WindowHost, count: u32, time: u64) -> bool {
        self.read_count = self.read_count.max(count);

        let positions: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                !entry.is_complete
                    && matches!(entry.event.moment, EventMoment::Read(read) if read <= count)
            })
            .map(|(position, _)| position)
            .collect();

        for &position in &positions {
            self.perform(position, host, time);
        }

        !positions.is_empty()
    }

    /// The events performed or refused, and those that never came with the reason, one per line; `None` without
    /// events.
    #[must_use]
    pub fn format(&self) -> Option<String> {
        if self.entries.is_empty() {
            return None;
        }

        let mut text = String::from("Window events");

        if !self.records.is_empty() {
            text.push_str(", in seconds since the program started");
            text.push_str(&self.describe_clock_start());
        }

        text.push(':');

        for record in &self.records {
            let _ = write!(
                text,
                "\n  {} {} → {}",
                ScriptWindow::seconds(record.time),
                record.event,
                match &record.outcome {
                    ActionOutcome::Success => "performed".to_owned(),
                    ActionOutcome::Refusal(refusal) => format!("refused: {refusal}"),
                    ActionOutcome::OtherWindow { target } => format!(
                        "refused: window {target} isn't open{}",
                        match self.show_times.len() {
                            0 => " (no window was shown)".to_owned(),
                            count => format!(" ({count} shown)"),
                        }
                    ),
                }
            );

            if let Some(window) = record.window {
                let _ = write!(text, " (window {window})");
            }
        }

        for entry in self.entries.iter().filter(|entry| !entry.is_complete) {
            let _ = write!(
                text,
                "\n  {} → not performed: {}",
                entry.event,
                self.describe_absence(entry)
            );
        }

        Some(text)
    }

    fn describe_clock_start(&self) -> String {
        let mut windows: Vec<u32> = self
            .entries
            .iter()
            .filter(|entry| matches!(entry.event.moment, EventMoment::After(_)))
            .map(|entry| entry.event.window)
            .collect();

        windows.sort_unstable();
        windows.dedup();

        if windows.is_empty() {
            return String::new();
        }

        let description = match &self.clock {
            WindowEventClock::Start => None,
            WindowEventClock::FirstOutput => self.output_start.map(|time| {
                format!(
                    "the first output, which came at {}",
                    ScriptWindow::seconds(time)
                )
            }),
            WindowEventClock::Output(output) => self.output_start.map(|time| {
                format!(
                    "the output {output:?}, which came at {}",
                    ScriptWindow::seconds(time)
                )
            }),
            WindowEventClock::Window => {
                Self::format_window_times(&windows, |place| self.show_times.get(place).copied())
                    .map(|window_times| format!("the window being shown: {window_times}"))
            }
            WindowEventClock::WindowText(target_text) => {
                Self::format_window_times(&windows, |place| {
                    self.text_times.get(place).copied().flatten()
                })
                .map(|window_times| {
                    format!("the window first showing {target_text:?}: {window_times}")
                })
            }
        };

        description.map_or_else(String::new, |description| {
            format!(" (`at_seconds` counts from {description})")
        })
    }

    fn format_window_times(
        windows: &[u32],
        find_time: impl Fn(usize) -> Option<u64>,
    ) -> Option<String> {
        let window_times: Vec<String> = windows
            .iter()
            .filter_map(|&window| {
                let place = usize::try_from(window).ok()?.checked_sub(1)?;

                Some(format!(
                    "window {window} at {}",
                    ScriptWindow::seconds(find_time(place)?)
                ))
            })
            .collect();

        (!window_times.is_empty()).then(|| window_times.join(", "))
    }

    fn describe_absence(&self, entry: &Entry) -> String {
        let window = entry.event.window;

        if let EventMoment::Read(read) = entry.event.moment {
            return format!(
                "the program read its window events {} (at_wait {read})",
                match self.read_count {
                    0 => "never".to_owned(),
                    1 => "once".to_owned(),
                    count => format!("{count} times"),
                }
            );
        }

        if let Some(due) = self.find_due(entry) {
            return format!("the run ended before {}", ScriptWindow::seconds(due));
        }

        match &self.clock {
            WindowEventClock::Start => "the program never started".to_owned(),
            WindowEventClock::FirstOutput => {
                "the program showed no output (window_events_from: first_output)".to_owned()
            }
            WindowEventClock::Output(text) => {
                format!("the terminal never showed {text:?} (window_events_from: output)")
            }
            WindowEventClock::Window => {
                format!("window {window} was never shown (window_events_from: window)")
            }
            WindowEventClock::WindowText(text) => {
                format!("window {window} never showed {text:?} (window_events_from: window_text)")
            }
        }
    }

    fn find_due(&self, entry: &Entry) -> Option<u64> {
        let EventMoment::After(delay) = entry.event.moment else {
            return None;
        };
        let place = usize::try_from(entry.event.window).ok()?.checked_sub(1)?;
        let start = match self.clock {
            WindowEventClock::Start => Some(0),
            WindowEventClock::FirstOutput | WindowEventClock::Output(_) => self.output_start,
            WindowEventClock::Window => self.show_times.get(place).copied(),
            WindowEventClock::WindowText(_) => self.text_times.get(place).copied().flatten(),
        }?;

        Some(start.saturating_add(u64::try_from(delay.as_millis()).unwrap_or(u64::MAX)))
    }

    /// The open window's place among the windows shown, from 1.
    fn find_open_ordinal(host: &WindowHost) -> Option<u32> {
        host.window()?.show_time()?;

        let former = host
            .former_windows()
            .iter()
            .filter(|window| window.show_time().is_some())
            .count();

        u32::try_from(former + 1).ok()
    }

    fn perform(&mut self, position: usize, host: &mut WindowHost, time: u64) {
        let entry = &mut self.entries[position];

        entry.is_complete = true;
        host.advance(time);

        let window = host.window().map(ScriptWindow::id);
        let target = entry.event.window;
        let outcome = if Self::find_open_ordinal(host) == Some(target) {
            match host.perform(&entry.event.action) {
                Ok(()) => ActionOutcome::Success,
                Err(refusal) => ActionOutcome::Refusal(refusal),
            }
        } else {
            ActionOutcome::OtherWindow { target }
        };

        self.records.push(ActionRecord {
            index: entry.index,
            time,
            event: entry.event.clone(),
            window,
            outcome,
        });
    }
}
