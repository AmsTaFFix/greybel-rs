use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Duration;

use greybel_runtime::protocol::Exit;
use greyhack_script_window::{WindowEventClock, WindowEventEntry};
use greyhack_terminal_text::{ImageTransform, OverlapExemption};
use rmcp::model::{JsonObject, Tool};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::server::program::{
    ImageComparisonRequest, Outcome, TerminalInspection, WindowEventRecord, WindowReport,
};
use crate::server::request::{
    ArgumentCheck, ComparisonDetail, Feature, ImageDetail, KeyClock, KeyInput, OptionalText,
    TerminalDetail,
};

/// One run of `run_tests` and what its terminal and exit must be.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TestCase {
    /// Name shown in the results; defaults to its number.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub name: Option<String>,
    /// A GreyScript file this case runs instead of the request's program, relative to the cases file of `cases_path`,
    /// else to the current folder.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub path: Option<String>,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Ordered program input lines.
    #[serde(default)]
    pub input: Vec<String>,
    /// Key presses for `poll_input` and any-key `user_input`, as for `run`.
    #[serde(default)]
    pub keys: Vec<KeyInput>,
    /// What `keys` times count from, as for `run`; default `start`.
    #[serde(default)]
    pub keys_from: KeyClock,
    /// A player's actions in the program's script windows, as for `run`.
    #[serde(default)]
    pub window_events: Vec<WindowEventEntry>,
    /// What `window_events` times count from, as for `run`; default `window`.
    #[serde(default)]
    pub window_events_from: WindowEventClock,
    /// The last script window the program showed, checked at exit.
    pub expected_window: Option<WindowExpectation>,
    /// The window events the program took with `wait_event` and `poll_event`, in order; simulated runs only.
    pub expected_events: Option<Vec<EventExpectation>>,
    /// Saves the last script window the program showed, drawn by Greybel's window core, as a PNG file.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub window_screenshot_path: Option<String>,
    /// A PNG or JPEG picture to compare with the last script window; the result lists how close they are.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub compare_window_image: Option<String>,
    /// With `compare_window_image`: where to save the picture beside the window as a PNG file.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub compare_window_path: Option<String>,
    /// Execution timeout of this case in seconds, overriding the request's: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Greybel features this case enables, overriding the request's; `[]` for a vanilla Grey Hack terminal.
    pub features: Option<Vec<Feature>>,
    /// The complete terminal text at exit. Trailing spaces of each line and empty lines at the end are ignored.
    pub expected_output: Option<String>,
    /// Texts the terminal must contain at exit.
    #[serde(default)]
    pub contains: Vec<String>,
    /// Texts the terminal must not contain at exit.
    #[serde(default)]
    pub excludes: Vec<String>,
    /// Numbers the terminal must show within a range, each the number after a text, such as
    /// `{"after": "walked ", "min": 32}`.
    #[serde(default)]
    pub numbers: Vec<NumberCheck>,
    /// How the program must end; default `completion`.
    #[serde(default)]
    pub expected_exit: ExitExpectation,
    /// This case's terminal text in the results, overriding the request's `terminal`.
    pub terminal: Option<TerminalDetail>,
    /// Saves the terminal at exit as a PNG file, drawn by Grey Hack in an in-game run.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub screenshot_path: Option<String>,
    /// A PNG or JPEG picture to compare with the terminal at exit; the result lists how close they are.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub compare_image: Option<String>,
    /// With `compare_image`: where to save the picture beside the screenshot as a PNG file.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub compare_path: Option<String>,
    /// Terminal window width in pixels for this case, overriding the request's `window_width`: from 100 to 4000.
    pub window_width: Option<u16>,
    /// Terminal window height in pixels for this case, overriding the request's `window_height`: from 100 to 4000.
    pub window_height: Option<u16>,
}

/// What the last script window must show at exit.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WindowExpectation {
    /// The window's title.
    pub title: Option<String>,
    /// Texts the window must show, matched against its visible text without rich-text tags.
    #[serde(default)]
    pub contains: Vec<String>,
    /// Widget values by id: a checkbox `1` or `0`, a dropdown's or list's index, or a field's text.
    #[serde(default)]
    pub values: BTreeMap<String, String>,
    /// Whether the window must be closed (true) or still open (false) at exit.
    pub closed: Option<bool>,
}

/// A window event the program took.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EventExpectation {
    /// The event's type.
    #[serde(rename = "type")]
    pub kind: EventKind,
    /// The widget's id; absent for `close`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum EventKind {
    Click,
    Submit,
    Change,
    Close,
}

/// A number in the terminal at exit and the range it must be in.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NumberCheck {
    /// The text right before the number; its last occurrence in the terminal counts.
    pub after: String,
    /// Smallest value allowed, inclusive.
    pub min: Option<f64>,
    /// Largest value allowed, inclusive.
    pub max: Option<f64>,
}

impl WindowExpectation {
    fn find_problems(&self, report: Option<&WindowReport>) -> Vec<String> {
        let Some(window) = report.and_then(WindowReport::find_last_window) else {
            return vec!["The program showed no script window.".to_owned()];
        };
        let mut problems = Vec::new();

        if let Some(title) = &self.title
            && window.title() != title
        {
            problems.push(format!(
                "The window's title is {:?}, not {title:?}.",
                window.title()
            ));
        }

        let text = window.visible_text();

        for part in &self.contains {
            if !text.contains(part.as_str()) {
                problems.push(format!("The window doesn't show {part:?}."));
            }
        }

        for (id, target) in &self.values {
            match window
                .widget(id)
                .map(|widget| (widget.kind(), widget.value()))
            {
                None => problems.push(format!("The window has no widget {id}.")),
                Some((kind, None)) => {
                    problems.push(format!("Widget {id} ({}) has no value.", kind.name()))
                }
                Some((_, Some(value))) if value != *target => problems.push(format!(
                    "Widget {id} has the value {value:?}, not {target:?}."
                )),
                Some(_) => {}
            }
        }

        if let Some(is_closure) = self.closed
            && window.closure().is_some() != is_closure
        {
            problems.push(
                if is_closure {
                    "The window is still open."
                } else {
                    "The window was closed."
                }
                .to_owned(),
            );
        }

        problems
    }
}

impl NumberCheck {
    fn find_problem(&self, screen: &str) -> Option<String> {
        let Some(start) = screen.rfind(self.after.as_str()) else {
            return Some(format!("The terminal doesn't contain {:?}.", self.after));
        };
        let tail = &screen[start + self.after.len()..];
        let length = tail
            .char_indices()
            .take_while(|&(index, character)| {
                character.is_ascii_digit() || character == '.' || (index == 0 && character == '-')
            })
            .count();
        let Ok(value) = tail[..length].parse::<f64>() else {
            return Some(format!(
                "The terminal has no number after {:?}.",
                self.after
            ));
        };

        match (self.min, self.max) {
            (Some(min), _) if value < min => Some(format!(
                "The number after {:?} is {value}, below the minimum {min}.",
                self.after
            )),
            (_, Some(max)) if value > max => Some(format!(
                "The number after {:?} is {value}, above the maximum {max}.",
                self.after
            )),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ExitExpectation {
    /// The program completes, also through `exit`.
    #[default]
    Completion,
    /// A runtime error.
    Crash,
    /// Completion or a runtime error, not a timeout or launch failure.
    Any,
}

pub struct CaseResult {
    label: String,
    problems: Vec<String>,
    pack_notes: Vec<String>,
    key_report: Option<String>,
    window_report: Option<String>,
    capture: String,
    screen: String,
    terminal: Option<TerminalDetail>,
}

impl CaseResult {
    pub fn with_capture(mut self, capture: String) -> Self {
        self.capture = capture;

        self
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseFile {
    cases: Vec<TestCase>,
}

impl TestCase {
    const SCREEN_LIMIT: usize = 4000;
    const SCREEN_LINE_LIMIT: usize = 20;

    pub fn read_file(path: &str, tool: Option<&Tool>) -> Result<Vec<Self>, String> {
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let case_entries = if value.is_array() {
            Some(&value)
        } else {
            value.get("cases")
        };

        if let (Some(tool), Some(case_entries)) = (tool, case_entries) {
            let arguments = JsonObject::from_iter([("cases".to_owned(), case_entries.clone())]);

            ArgumentCheck::new(&tool.input_schema).verify(&arguments)?;
        }

        let mut cases: Vec<Self> = if value.is_array() {
            serde_json::from_value(value)
        } else {
            serde_json::from_value::<CaseFile>(value).map(|file| file.cases)
        }
        .map_err(|error| error.to_string())?;
        let folder = std::path::Path::new(path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new(""));

        for case in &mut cases {
            for path in [
                &mut case.path,
                &mut case.screenshot_path,
                &mut case.compare_image,
                &mut case.compare_path,
                &mut case.window_screenshot_path,
                &mut case.compare_window_image,
                &mut case.compare_window_path,
            ]
            .into_iter()
            .flatten()
            {
                if std::path::Path::new(path.as_str()).is_relative() {
                    *path = folder.join(&*path).display().to_string();
                }
            }
        }

        Ok(cases)
    }

    pub fn check(&self, index: usize, outcome: &Outcome, timeout: Duration) -> CaseResult {
        let label = match &self.name {
            Some(name) => format!("{} \"{name}\"", index + 1),
            None => (index + 1).to_string(),
        };
        let mut problems = Vec::new();
        let exit_matches = matches!(
            (self.expected_exit, &outcome.exit),
            (
                ExitExpectation::Any,
                Ok(Exit::Completion | Exit::Crash { .. })
            ) | (ExitExpectation::Completion, Ok(Exit::Completion))
                | (ExitExpectation::Crash, Ok(Exit::Crash { .. }))
        );

        if !exit_matches {
            problems.push(match outcome.format_summary(timeout) {
                Ok(summary) => summary,
                Err(failure) => format!("The program didn't start: {failure}"),
            });
        }

        problems.extend(outcome.key_clock_failure.clone());

        if let Some(reference) = &self.expected_output {
            problems.extend(Self::find_difference(reference, &outcome.screen));
        }

        for text in &self.contains {
            if !outcome.screen.contains(text.as_str()) {
                problems.push(format!("The terminal doesn't contain {text:?}."));
            }
        }

        for text in &self.excludes {
            if outcome.screen.contains(text.as_str()) {
                problems.push(format!("The terminal contains {text:?}."));
            }
        }

        problems.extend(
            self.numbers
                .iter()
                .filter_map(|check| check.find_problem(&outcome.screen)),
        );

        if let Some(expectation) = &self.expected_window {
            problems.extend(expectation.find_problems(outcome.window.as_ref()));
        }

        if let Some(events) = &self.expected_events {
            problems.extend(Self::find_event_problem(events, outcome.window.as_ref()));
        }

        CaseResult {
            label,
            problems,
            pack_notes: if exit_matches {
                outcome.pack_notes.clone()
            } else {
                Vec::new()
            },
            key_report: outcome
                .key_deliveries
                .clone()
                .filter(|_| !self.keys.is_empty()),
            window_report: outcome
                .window
                .as_ref()
                .map(|report| report.text().to_owned()),
            capture: String::new(),
            screen: outcome.screen.clone(),
            terminal: self.terminal,
        }
    }

    pub fn select_window_size(&self, width: Option<u16>, height: Option<u16>) -> (u16, u16) {
        TerminalInspection::clamp_window_size(
            self.window_width.or(width),
            self.window_height.or(height),
        )
    }

    pub fn create_inspection(&self, (width, height): (u16, u16)) -> Option<TerminalInspection> {
        if self.screenshot_path.is_none() && self.compare_image.is_none() {
            return None;
        }

        let (width, height) = (f32::from(width), f32::from(height));

        Some(TerminalInspection {
            terminal: TerminalDetail::None,
            report: None,
            screenshot: true,
            screenshot_path: self.screenshot_path.clone().map(Into::into),
            text_path: None,
            images: ImageDetail::Files,
            image_transform: ImageTransform::new(None, 1.0),
            comparison: self
                .compare_image
                .clone()
                .map(|path| ImageComparisonRequest {
                    path: path.into(),
                    detail: ComparisonDetail::default(),
                    region: None,
                    output_path: self.compare_path.clone().map(Into::into),
                }),
            overlap_exemption: OverlapExemption::default(),
            overlap_glyphs: Vec::new(),
            width,
            height,
        })
    }

    pub fn format_summary(
        results: &[CaseResult],
        entry_note: Option<&str>,
        terminal: TerminalDetail,
        terminal_on_pass: bool,
    ) -> String {
        let pass_count = results
            .iter()
            .filter(|result| result.problems.is_empty())
            .count();
        let mut text = format!("{pass_count} of {} cases passed.\n", results.len());

        if let Some(note) = entry_note {
            let _ = writeln!(text, "{note}");
        }

        for result in results {
            let is_pass = result.problems.is_empty();

            let _ = write!(
                text,
                "\n{} {}",
                if is_pass { "PASS" } else { "FAIL" },
                result.label
            );

            for problem in &result.problems {
                let _ = write!(text, "\n  {}", problem.replace('\n', "\n  "));
            }

            for note in &result.pack_notes {
                let _ = write!(text, "\n  {note}");
            }

            if !is_pass && let Some(report) = &result.key_report {
                let _ = write!(text, "\n  {}", report.replace('\n', "\n  "));
            }

            if !is_pass && let Some(report) = &result.window_report {
                let _ = write!(text, "\n  {}", report.replace('\n', "\n  "));
            }

            for line in result
                .capture
                .lines()
                .filter(|line| !line.is_empty() && *line != "Notes:")
            {
                let _ = write!(text, "\n  {line}");
            }

            if !is_pass || terminal_on_pass {
                text.push_str(&Self::format_screen(
                    &result.screen,
                    result.terminal.unwrap_or(terminal),
                ));
            }
        }

        text
    }

    pub fn capture_window(&self, outcome: &Outcome) -> String {
        if self.window_screenshot_path.is_none() && self.compare_window_image.is_none() {
            return String::new();
        }

        let Some(window) = outcome
            .window
            .as_ref()
            .and_then(WindowReport::find_last_window)
            .filter(|window| window.show_time().is_some())
        else {
            return "The program showed no script window to save or compare.".to_owned();
        };
        let image = window.draw(1.0);
        let mut notes = Vec::new();

        if let Some(path) = &self.window_screenshot_path {
            notes.push(TerminalInspection::save_png(
                std::path::Path::new(path),
                "window screenshot",
                &image.encode_png(),
            ));
        }

        if let Some(path) = &self.compare_window_image {
            let request = ImageComparisonRequest {
                path: path.into(),
                detail: ComparisonDetail::default(),
                region: None,
                output_path: self.compare_window_path.clone().map(Into::into),
            };

            notes.extend(TerminalInspection::compare_images(&request, &image).0);
        }

        notes.join("\n")
    }

    fn find_event_problem(
        events: &[EventExpectation],
        report: Option<&WindowReport>,
    ) -> Option<String> {
        let program_events = report
            .map(WindowReport::list_event_records)
            .unwrap_or_default();
        let case_events: Vec<WindowEventRecord> = events
            .iter()
            .map(|event| WindowEventRecord {
                kind: match event.kind {
                    EventKind::Click => "click",
                    EventKind::Submit => "submit",
                    EventKind::Change => "change",
                    EventKind::Close => "close",
                },
                id: event.id.clone(),
            })
            .collect();
        let describe = |events: &[WindowEventRecord]| {
            if events.is_empty() {
                return "none".to_owned();
            }

            events
                .iter()
                .map(|event| match &event.id {
                    Some(id) => format!("{} {id}", event.kind),
                    None => event.kind.to_owned(),
                })
                .collect::<Vec<_>>()
                .join(", ")
        };

        (program_events != case_events).then(|| {
            format!(
                "The program took the window events {}, not {}.",
                describe(&program_events),
                describe(&case_events)
            )
        })
    }

    fn format_screen(screen: &str, terminal: TerminalDetail) -> String {
        let Some(screen) = terminal.select_text(screen.trim_end()) else {
            return String::new();
        };
        let lines: Vec<&str> = screen.lines().collect();
        let excess_lines = lines.len().saturating_sub(Self::SCREEN_LINE_LIMIT);
        let tail = lines[excess_lines..].join("\n");
        let excess_characters = tail.chars().count().saturating_sub(Self::SCREEN_LIMIT);
        let screen: String = tail.chars().skip(excess_characters).collect();
        let mut text = "\n  Terminal:".to_owned();

        if excess_lines > 0 {
            let _ = write!(text, "\n  ... {excess_lines} earlier lines omitted");
        }

        if excess_characters > 0 {
            let _ = write!(
                text,
                "\n  ... {excess_characters} earlier characters omitted"
            );
        }

        let _ = write!(text, "\n  {}", screen.replace('\n', "\n  "));

        text
    }

    fn find_difference(reference: &str, actual: &str) -> Option<String> {
        let normalize_lines = |text: &str| -> Vec<String> {
            let mut lines: Vec<String> = text
                .lines()
                .map(|line| line.trim_end().to_owned())
                .collect();

            while lines.last().is_some_and(String::is_empty) {
                lines.pop();
            }

            lines
        };
        let (reference, actual) = (normalize_lines(reference), normalize_lines(actual));
        let line = (0..reference.len().max(actual.len()))
            .find(|&index| reference.get(index) != actual.get(index))?;
        let show =
            |line: Option<&String>| line.map_or("no line".to_owned(), |line| format!("{line:?}"));

        Some(format!(
            "The output differs at line {}: expected {}, got {}.",
            line + 1,
            show(reference.get(line)),
            show(actual.get(line))
        ))
    }
}
