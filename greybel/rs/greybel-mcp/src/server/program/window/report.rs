use std::fmt::Write as _;
use std::time::Duration;

use greybel_io::GuiEventReport;
use greyhack_script_window::ScriptWindow;

pub struct WindowReport {
    windows: Vec<ScriptWindow>,
    reports: Vec<(u64, GuiEventReport)>,
    timeline: Vec<(u64, Option<ScriptWindow>)>,
    text: String,
    is_game: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowEventRecord {
    pub kind: &'static str,
    pub id: Option<String>,
}

impl WindowReport {
    pub(super) fn new(
        windows: Vec<ScriptWindow>,
        reports: Vec<(u64, GuiEventReport)>,
        errors: &[(u64, String)],
        actions: Option<String>,
        timeline: Vec<(u64, Option<ScriptWindow>)>,
        is_game: bool,
    ) -> Self {
        let mut report = Self {
            windows,
            reports,
            timeline,
            text: String::new(),
            is_game,
        };

        report.text = report.format(errors, actions);

        report
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn find_last_window(&self) -> Option<&ScriptWindow> {
        self.windows
            .iter()
            .rev()
            .find(|window| window.show_time().is_some())
            .or_else(|| self.windows.last())
    }

    pub fn draw_last_window(&self) -> Option<Vec<u8>> {
        let window = self
            .windows
            .iter()
            .rev()
            .find(|window| window.show_time().is_some())?;

        Some(window.draw(1.0).encode_png())
    }

    pub fn find_window_at(&self, time: Duration) -> Option<&ScriptWindow> {
        let time = u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
        let index = self.timeline.partition_point(|(change, _)| *change <= time);

        self.timeline.get(index.checked_sub(1)?)?.1.as_ref()
    }

    /// Grey Hack does not report the events its program takes.
    pub fn list_event_records(&self) -> Vec<WindowEventRecord> {
        self.reports
            .iter()
            .filter(|(_, report)| report.drop.is_none())
            .map(|(_, report)| WindowEventRecord {
                kind: report.kind.name(),
                id: report.id.clone(),
            })
            .collect()
    }

    fn format(&self, errors: &[(u64, String)], actions: Option<String>) -> String {
        let owners = self.find_owners();
        let mut text = String::from("Script windows:");

        if self.windows.is_empty() {
            text.push_str(" none");
        }

        for (index, window) in self.windows.iter().enumerate() {
            let _ = write!(text, "\n{}", window.dump().trim_end());

            if self.is_game {
                text.push_str(
                    "\nprogram events: taken by Grey Hack's GuiState, which doesn't report them",
                );

                continue;
            }

            let events: Vec<String> = self
                .reports
                .iter()
                .zip(&owners)
                .filter(|(_, owner)| **owner == Some(index))
                .map(|((time, report), _)| Self::describe_report(*time, report))
                .collect();

            let _ = write!(
                text,
                "\nprogram events: {}",
                if events.is_empty() {
                    "none".to_owned()
                } else {
                    events.join(" · ")
                }
            );
        }

        let others: Vec<String> = self
            .reports
            .iter()
            .zip(&owners)
            .filter(|(_, owner)| owner.is_none())
            .map(|((time, report), _)| Self::describe_report(*time, report))
            .collect();

        if !others.is_empty() {
            let _ = write!(text, "\nother program events: {}", others.join(" · "));
        }

        for (time, error) in errors {
            let _ = write!(
                text,
                "\nAt {:.2} s the page stopped applying a flush of window ops, as Grey Hack's client would: {error}",
                Self::to_seconds(*time)
            );
        }

        if let Some(actions) = actions {
            let _ = write!(text, "\n{actions}");
        }

        text
    }

    fn find_owners(&self) -> Vec<Option<usize>> {
        self.reports
            .iter()
            .map(|(time, report)| {
                self.windows.iter().rposition(|window| {
                    i64::from(window.id()) == i64::from(report.window)
                        && window.creation_time() <= *time
                })
            })
            .collect()
    }

    fn describe_report(time: u64, report: &GuiEventReport) -> String {
        format!("{:.2} s {}", Self::to_seconds(time), report.describe())
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "Run times in milliseconds are far below f64's integer precision"
    )]
    fn to_seconds(time: u64) -> f64 {
        time as f64 / 1000.0
    }
}
