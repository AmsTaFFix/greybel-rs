use std::fmt::Write as _;
use std::time::Duration;

use super::GameEstimate;

pub struct WorkSpread {
    estimates: Vec<GameEstimate>,
    run_count: usize,
    is_game: bool,
}

impl WorkSpread {
    pub const MAX_RUN_COUNT: u8 = 10;
    pub const MIN_RUN_COUNT: u8 = 2;

    pub fn new(estimates: Vec<GameEstimate>, run_count: usize, is_game: bool) -> Self {
        Self {
            estimates,
            run_count,
            is_game,
        }
    }

    pub fn format(&self) -> String {
        let (measure, unit) = if self.is_game {
            ("Work per game frame measured in Grey Hack", "game frames")
        } else {
            ("Work per frame", "frames")
        };

        if self.estimates.is_empty() {
            return format!(
                "\n{measure} over {} runs: none; the runs had no {unit} after the first.",
                self.run_count
            );
        }

        let mut text = format!(
            "\n{measure} over {} runs ({} with {unit} after the first), as the median across runs (lowest–highest):",
            self.run_count,
            self.estimates.len()
        );
        let names = ["median", "90th percentile", "max"];

        for (index, name) in names.into_iter().enumerate() {
            let mut values: Vec<Duration> = self
                .estimates
                .iter()
                .map(|estimate| estimate.figures()[index])
                .collect();

            values.sort_unstable();

            let middle = GameEstimate::to_milliseconds(values[values.len() / 2]);
            let lowest = GameEstimate::to_milliseconds(values[0]);
            let highest = GameEstimate::to_milliseconds(values[values.len() - 1]);
            let spread = if middle > 0.0 {
                (highest - lowest) / 2.0 / middle * 100.0
            } else {
                0.0
            };

            let _ = write!(
                text,
                "\n  {name}: {middle:.2} ms ({lowest:.2}–{highest:.2} ms, ±{spread:.0}% of the median)"
            );
        }

        text.push_str("\nThe other figures are from the first run.");

        text
    }
}
