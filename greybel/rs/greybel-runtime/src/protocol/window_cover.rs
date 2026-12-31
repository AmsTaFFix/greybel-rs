use std::time::Duration;

use super::GameWindowCover;

impl GameWindowCover {
    #[must_use]
    pub fn new(cover_time: Duration, run_time: Duration) -> Self {
        Self {
            covered_microseconds: u64::try_from(cover_time.as_micros()).unwrap_or(u64::MAX),
            run_microseconds: u64::try_from(run_time.max(cover_time).as_micros())
                .unwrap_or(u64::MAX),
        }
    }

    #[must_use]
    pub const fn add(self, other: &Self) -> Self {
        Self {
            covered_microseconds: self
                .covered_microseconds
                .saturating_add(other.covered_microseconds),
            run_microseconds: self.run_microseconds.saturating_add(other.run_microseconds),
        }
    }

    #[must_use]
    pub fn describe(&self) -> Option<String> {
        self.describe_span(&format!(
            "this {} run",
            Self::format_seconds(self.run_microseconds)
        ))
    }

    #[must_use]
    pub fn describe_runs(&self) -> Option<String> {
        self.describe_span(&format!(
            "these runs' {}",
            Self::format_seconds(self.run_microseconds)
        ))
    }

    fn describe_span(&self, span: &str) -> Option<String> {
        (self.covered_microseconds > 0).then(|| {
            format!(
                "Grey Hack's window was covered for {} of {span}; macOS can then slow the game to about one frame per \
                 second, which affects frame times, request times and screenshots. Keep the window visible for \
                 measurements.",
                Self::format_seconds(self.covered_microseconds)
            )
        })
    }

    fn format_seconds(microseconds: u64) -> String {
        format!("{:.1} s", Duration::from_micros(microseconds).as_secs_f64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_describe_a_covered_run() {
        let cover =
            GameWindowCover::new(Duration::from_millis(12_400), Duration::from_millis(20_100));

        assert_eq!(
            cover.describe().as_deref(),
            Some(
                "Grey Hack's window was covered for 12.4 s of this 20.1 s run; macOS can then slow the game to about \
                 one frame per second, which affects frame times, request times and screenshots. Keep the window \
                 visible for measurements."
            )
        );
    }

    #[test]
    fn should_omit_the_note_for_a_visible_window() {
        let cover = GameWindowCover::new(Duration::ZERO, Duration::from_secs(3));

        assert_eq!(cover.describe(), None);
    }

    #[test]
    fn should_never_describe_more_cover_than_run() {
        let cover = GameWindowCover::new(Duration::from_secs(2), Duration::from_secs(1));

        assert_eq!(cover.run_microseconds, 2_000_000);
    }

    #[test]
    fn should_add_the_runs_of_several_cases() {
        let cover = GameWindowCover::new(Duration::from_secs(1), Duration::from_secs(3)).add(
            &GameWindowCover::new(Duration::ZERO, Duration::from_secs(2)),
        );

        assert!(cover.describe_runs().is_some_and(|note| {
            note.starts_with("Grey Hack's window was covered for 1.0 s of these runs' 5.0 s;")
        }));
    }
}
