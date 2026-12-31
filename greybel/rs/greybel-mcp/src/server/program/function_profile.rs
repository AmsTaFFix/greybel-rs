use std::fmt::Write as _;
use std::time::Duration;

use greybel_runtime::protocol::{CallMeasurement, ProfileReport};
use greyhack_terminal_video::FrameLog;

use crate::server::request::Location;

struct FunctionProfileRow {
    place: String,
    name: String,
    totals: CallMeasurement,
    after_first_output: Option<CallMeasurement>,
    last_call: Duration,
}

/// The frames after the first and their interpreter work, which `per_frame` divides function times by.
#[derive(Debug, Clone, Copy)]
pub struct FrameWork {
    pub count: usize,
    pub work: Duration,
}

impl FrameWork {
    pub fn new(frames: &FrameLog) -> Self {
        let frames = frames.list_from(2);

        Self {
            count: frames.len(),
            work: frames.iter().filter_map(|(_, frame)| frame.work_time).sum(),
        }
    }
}

pub struct FunctionProfileTable {
    rows: Vec<FunctionProfileRow>,
}

impl FunctionProfileTable {
    const ROW_LIMIT: usize = 15;

    pub fn new(report: &ProfileReport<'_>) -> Self {
        let rows = report
            .functions
            .iter()
            .map(|function| FunctionProfileRow {
                place: function
                    .location
                    .as_ref()
                    .map(|location| {
                        format!(
                            " at {}",
                            Location {
                                uri: &location.uri,
                                line: location.line,
                                character: location.character,
                            }
                        )
                    })
                    .unwrap_or_default(),
                name: function.name.clone(),
                totals: CallMeasurement {
                    calls: function.calls,
                    total_microseconds: function.total_microseconds,
                    self_microseconds: function.self_microseconds,
                    wait_microseconds: function.wait_microseconds,
                },
                after_first_output: function.after_first_output,
                last_call: Duration::from_micros(function.last_call_microseconds),
            })
            .collect();

        Self { rows }
    }

    pub fn format(
        &self,
        limit: Option<u32>,
        is_per_frame: bool,
        first_frame: Option<Duration>,
        frame_work: Option<FrameWork>,
    ) -> String {
        let has_frame_totals = self.rows.iter().any(|row| row.after_first_output.is_some());
        let mut rows: Vec<(&FunctionProfileRow, &CallMeasurement)> = self
            .rows
            .iter()
            .filter_map(|row| match (is_per_frame, has_frame_totals) {
                (false, _) => Some((row, &row.totals)),
                (true, true) => row
                    .after_first_output
                    .as_ref()
                    .filter(|totals| totals.calls > 0 || totals.self_microseconds > 0)
                    .map(|totals| (row, totals)),
                (true, false) => first_frame
                    .is_some_and(|frame| row.last_call > frame)
                    .then_some((row, &row.totals)),
            })
            .collect();

        rows.sort_by_key(|(_, totals)| std::cmp::Reverse(totals.self_microseconds));

        let limit = limit.map_or(Self::ROW_LIMIT, |limit| {
            if limit == 0 {
                usize::MAX
            } else {
                limit as usize
            }
        });
        let mut text = format!(
            "Functions by self time (total includes called functions; waiting is time in `wait`, `user_input`, \
             `poll_input` and other waits), {} of {}:",
            rows.len().min(limit),
            rows.len()
        );

        let frame_work =
            frame_work.filter(|frames| is_per_frame && has_frame_totals && frames.count > 0);

        match (is_per_frame, has_frame_totals) {
            (true, true) if frame_work.is_some() => text.push_str(
                "\nCalls and times after the first frame; \"per frame\" divides self time by the frames after the \
                 first, and the percentage is its share of their interpreter work.",
            ),
            (true, true) => text.push_str("\nCalls and times after the first frame."),
            (true, false) => text.push_str(
                "\nOnly functions called after the first frame are shown; their numbers include the calls before it.",
            ),
            (false, _) => {}
        }

        for (row, totals) in rows.into_iter().take(limit) {
            let _ = write!(
                text,
                "\n  {}{}: {} calls, self {}, total {}, waiting {}",
                row.name,
                row.place,
                totals.calls,
                Self::format_microseconds(totals.self_microseconds),
                Self::format_microseconds(totals.total_microseconds),
                Self::format_microseconds(totals.wait_microseconds)
            );

            if let Some(frames) = frame_work {
                let self_time = Duration::from_micros(totals.self_microseconds);
                let share = if frames.work.is_zero() {
                    0.0
                } else {
                    self_time.as_secs_f64() / frames.work.as_secs_f64() * 100.0
                };

                let _ = write!(
                    text,
                    ", {:.2} ms per frame ({share:.0}% of frame work)",
                    self_time.as_secs_f64() * 1000.0
                        / f64::from(u32::try_from(frames.count).unwrap_or(u32::MAX))
                );
            }
        }

        text
    }

    fn format_microseconds(microseconds: u64) -> String {
        let duration = Duration::from_micros(microseconds);

        if duration >= Duration::from_secs(1) {
            format!("{:.2} s", duration.as_secs_f64())
        } else {
            format!("{:.1} ms", duration.as_secs_f64() * 1000.0)
        }
    }
}
