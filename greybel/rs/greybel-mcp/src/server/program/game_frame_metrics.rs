use std::time::Duration;

use greybel_io::GameFrame;

#[derive(Default)]
pub struct GameFrameMetrics {
    frames: Vec<GameFrame>,
}

impl GameFrameMetrics {
    pub const fn new() -> Self {
        Self { frames: Vec::new() }
    }

    pub fn add(&mut self, frame: &GameFrame) {
        self.frames.push(GameFrame {
            png: None,
            ..frame.clone()
        });
    }

    pub fn format(&self) -> Option<String> {
        let mut sections = Vec::new();

        if let Some(text) = self.format_text() {
            sections.push(text);
        }

        if let Some(extension) = self.format_extension() {
            sections.push(extension);
        }

        (!sections.is_empty()).then(|| sections.join("\n"))
    }

    pub fn format_shows(&self, frame_count: usize) -> Option<String> {
        let mut counts: Vec<u32> = self
            .list_command_frames()
            .iter()
            .map(|frame| frame.show_count.unwrap_or(0))
            .collect();

        if counts.is_empty() {
            return None;
        }

        let total: u64 = counts.iter().map(|&count| u64::from(count)).sum();

        counts.resize(frame_count.max(counts.len()), 0);
        counts.sort_unstable();

        Some(format!(
            "Game frames carried {total} scene frames (`Show` commands): median {} per game frame, max {}.",
            counts[(counts.len() - 1) / 2],
            counts[counts.len() - 1]
        ))
    }

    pub fn format_captures(&self) -> Option<String> {
        let mut times: Vec<u64> = self
            .frames
            .iter()
            .filter_map(|frame| frame.capture_microseconds)
            .collect();

        if times.is_empty() {
            return None;
        }

        let total: u64 = times.iter().sum();
        let span = self
            .frames
            .iter()
            .map(|frame| frame.time_microseconds)
            .max()
            .unwrap_or(0)
            .saturating_sub(
                self.frames
                    .iter()
                    .map(|frame| frame.time_microseconds)
                    .min()
                    .unwrap_or(0),
            );
        let share = if span > 0 {
            format!(", {}% of the run", (total * 100).div_ceil(span))
        } else {
            String::new()
        };

        times.sort_unstable();

        Some(format!(
            "Grey Hack drew images of {} of {}: median {} each, max {}, on its main thread{share} (after each image \
             it skips images for four times its time). Each image lengthens its game frame by that time, so measure \
             frame times without `frames`.",
            times.len(),
            Self::count_game_frames(self.frames.len()),
            Self::format_time(times[(times.len() - 1) / 2]),
            Self::format_time(times[times.len() - 1])
        ))
    }

    fn list_command_frames(&self) -> Vec<&GameFrame> {
        self.frames
            .iter()
            .filter(|frame| frame.command_character_count.is_some_and(|count| count > 0))
            .collect()
    }

    fn format_text(&self) -> Option<String> {
        let layout_samples: Vec<(u64, u32, u64)> = self
            .frames
            .iter()
            .filter_map(|frame| {
                let characters = frame.character_count.filter(|&count| count > 0)?;

                Some((
                    frame.layout_microseconds?,
                    characters,
                    frame.time_microseconds,
                ))
            })
            .collect();
        let &(longest, characters, time) =
            layout_samples.iter().max_by_key(|(layout, ..)| *layout)?;
        let mut times: Vec<u64> = layout_samples.iter().map(|(layout, ..)| *layout).collect();

        times.sort_unstable();

        let percentile = |share: usize| times[(times.len() - 1) * share / 100];

        Some(format!(
            "Grey Hack's terminal laid out printed text in {}: median {}, 90th percentile {}, longest {} ({characters} \
             characters at {:.2} s). It lays out text on the game's main thread beside the running program, so a long \
             layout delays the game frame that draws it.",
            Self::count_game_frames(times.len()),
            Self::format_time(percentile(50)),
            Self::format_time(percentile(90)),
            Self::format_time(longest),
            Duration::from_micros(time).as_secs_f64()
        ))
    }

    fn format_extension(&self) -> Option<String> {
        let frames = self.list_command_frames();

        if frames.is_empty() {
            return None;
        }

        let mut times: Vec<u64> = frames
            .iter()
            .map(|frame| frame.extension_microseconds.unwrap_or(0))
            .collect();
        let mut characters: Vec<u32> = frames
            .iter()
            .filter_map(|frame| frame.command_character_count)
            .collect();

        times.sort_unstable();
        characters.sort_unstable();

        Some(format!(
            "Grey Hack ran the terminal-extension commands of {}: median {}, 90th percentile {}, max {}; median {} \
             command characters per game frame.",
            Self::count_game_frames(times.len()),
            Self::format_time(times[(times.len() - 1) / 2]),
            Self::format_time(times[(times.len() - 1) * 90 / 100]),
            Self::format_time(times[times.len() - 1]),
            characters[(characters.len() - 1) / 2]
        ))
    }

    fn count_game_frames(count: usize) -> String {
        match count {
            1 => "1 game frame".to_owned(),
            count => format!("{count} game frames"),
        }
    }

    fn format_time(microseconds: u64) -> String {
        format!(
            "{:.1} ms",
            Duration::from_micros(microseconds).as_secs_f64() * 1000.0
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_report_text_and_extension_times_of_game_frames_separately() {
        let mut metrics = GameFrameMetrics::new();

        metrics.add(&frame(1_000, 10, 0, 0, 0));
        metrics.add(&frame(3_000, 20, 0, 0, 0));
        metrics.add(&frame(0, 0, 2_000, 30, 2));
        metrics.add(&frame(0, 0, 8_000, 50, 3));

        assert_eq!(
            metrics.format().as_deref(),
            Some(
                "Grey Hack's terminal laid out printed text in 2 game frames: median 1.0 ms, 90th percentile 1.0 ms, \
                 longest 3.0 ms (20 characters at 0.00 s). It lays out text on the game's main thread beside the \
                 running program, so a long layout delays the game frame that draws it.\nGrey Hack ran the \
                 terminal-extension commands of 2 game frames: median 2.0 ms, 90th percentile 2.0 ms, max 8.0 ms; \
                 median 30 command characters per game frame."
            )
        );
    }

    #[test]
    fn should_count_scene_frames_across_game_frames() {
        let mut metrics = GameFrameMetrics::new();

        metrics.add(&frame(1_000, 10, 0, 0, 0));
        metrics.add(&frame(0, 0, 2_000, 30, 2));
        metrics.add(&frame(0, 0, 8_000, 50, 3));

        assert_eq!(
            metrics.format_shows(4).as_deref(),
            Some(
                "Game frames carried 5 scene frames (`Show` commands): median 0 per game frame, max 3."
            )
        );
    }

    #[test]
    fn should_count_a_game_frame_with_text_and_commands_once() {
        let mut metrics = GameFrameMetrics::new();

        metrics.add(&frame(1_000, 10, 2_000, 30, 2));

        assert_eq!(
            metrics.format().as_deref(),
            Some(
                "Grey Hack's terminal laid out printed text in 1 game frame: median 1.0 ms, 90th percentile 1.0 ms, \
                 longest 1.0 ms (10 characters at 0.00 s). It lays out text on the game's main thread beside the \
                 running program, so a long layout delays the game frame that draws it.\nGrey Hack ran the \
                 terminal-extension commands of 1 game frame: median 2.0 ms, 90th percentile 2.0 ms, max 2.0 ms; \
                 median 30 command characters per game frame."
            )
        );
        assert_eq!(
            metrics.format_shows(1).as_deref(),
            Some(
                "Game frames carried 2 scene frames (`Show` commands): median 2 per game frame, max 2."
            )
        );
    }

    #[test]
    fn should_count_scene_frames_per_game_frame_without_the_unseen_frame_note() {
        let mut metrics = GameFrameMetrics::new();

        metrics.add(&frame(0, 0, 2_000, 30, 40));
        metrics.add(&frame(0, 0, 2_000, 30, 60));

        assert_eq!(
            metrics.format_shows(2).as_deref(),
            Some(
                "Game frames carried 100 scene frames (`Show` commands): median 40 per game frame, max 60."
            )
        );
    }

    #[test]
    fn should_report_the_time_grey_hack_spent_drawing_frame_images() {
        let mut metrics = GameFrameMetrics::new();

        for (time, capture) in [
            (0, Some(10_000)),
            (20_000, None),
            (60_000, Some(8_000)),
            (100_000, None),
        ] {
            metrics.add(&GameFrame {
                time_microseconds: time,
                capture_microseconds: capture,
                ..frame(0, 0, 0, 0, 0)
            });
        }

        assert_eq!(
            metrics.format_captures().as_deref(),
            Some(
                "Grey Hack drew images of 2 of 4 game frames: median 8.0 ms each, max 10.0 ms, on its main thread, 18% \
                 of the run (after each image it skips images for four times its time). Each image lengthens its game \
                 frame by that time, so measure frame times without `frames`."
            )
        );
        assert_eq!(GameFrameMetrics::new().format_captures(), None);
    }

    #[test]
    fn should_omit_times_of_game_frames_without_a_capture() {
        let mut metrics = GameFrameMetrics::new();

        metrics.add(&GameFrame {
            time_microseconds: 0,
            layout_microseconds: None,
            character_count: None,
            extension_microseconds: None,
            command_character_count: None,
            show_count: None,
            png: None,
            capture_microseconds: None,
        });

        assert_eq!(metrics.format(), None);
        assert_eq!(metrics.format_shows(1), None);
    }

    fn frame(
        layout_microseconds: u64,
        character_count: u32,
        extension_microseconds: u64,
        command_character_count: u32,
        show_count: u32,
    ) -> GameFrame {
        GameFrame {
            time_microseconds: 0,
            layout_microseconds: Some(layout_microseconds),
            character_count: Some(character_count),
            extension_microseconds: Some(extension_microseconds),
            command_character_count: Some(command_character_count),
            show_count: Some(show_count),
            png: None,
            capture_microseconds: None,
        }
    }
}
