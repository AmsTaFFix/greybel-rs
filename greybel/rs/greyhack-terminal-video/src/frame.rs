use std::fmt::Write as _;
use std::time::Duration;

use greybel_terminal_extension::RegionLayout;
use greyhack_terminal_text::RgbaImage;
use text_mesh_core::TerminalOutput;

#[derive(Debug, Clone, Default)]
pub struct Frame {
    pub time: Duration,
    pub rich_lines: Vec<String>,
    /// UTF-16 units printed in the batch, tags included, as Grey Hack counts them.
    pub units: usize,
    pub prints: usize,
    pub has_replace: bool,
    pub replace_count: usize,
    pub show_count: usize,
    /// Interpreter time since the previous frame without awaited calls; absent when the runtime doesn't report it.
    pub work_time: Option<Duration>,
    /// Only an in-game terminal capture reports this.
    pub layout_time: Option<Duration>,
    /// Grey Hack's image; absent uses the simulator renderer.
    pub image: Option<RgbaImage>,
    pub region_layout: RegionLayout,
}

#[derive(Debug, Default)]
pub struct FrameLog {
    frames: Vec<Frame>,
    drop_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FrameSelection {
    Count(usize),
    Interval(Duration),
    Times(Vec<Duration>),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameWindow {
    pub from: Option<Duration>,
    pub to: Option<Duration>,
}

impl FrameWindow {
    pub const fn is_open(&self) -> bool {
        self.from.is_none() && self.to.is_none()
    }

    pub fn filter<'a>(&self, frames: &[(usize, &'a Frame)]) -> Vec<(usize, &'a Frame)> {
        frames
            .iter()
            .filter(|(_, frame)| {
                self.from.is_none_or(|from| frame.time >= from)
                    && self.to.is_none_or(|to| frame.time <= to)
            })
            .copied()
            .collect()
    }

    pub fn format(&self) -> String {
        match (self.from, self.to) {
            (Some(from), Some(to)) => format!(
                " recorded from {:.2} s to {:.2} s",
                from.as_secs_f64(),
                to.as_secs_f64()
            ),
            (Some(from), None) => format!(" recorded from {:.2} s", from.as_secs_f64()),
            (None, Some(to)) => format!(" recorded until {:.2} s", to.as_secs_f64()),
            (None, None) => String::new(),
        }
    }
}

impl FrameLog {
    const BATCH_LIMIT: usize = 160_000;
    pub const FRAME_LIMIT: usize = 2000;
    /// Program frames per terminal update above which most of them are never seen.
    const FRAME_PER_UPDATE_LIMIT: usize = 2;
    const GAME_FRAME_UNIT: &str = "game frame";
    /// Tag characters below Grey Hack's per-line limit at which a printed line counts as close to it.
    const TAG_MARGIN: usize = 32;

    /// Each terminal update, or each game frame of an in-game run, displays only its latest frame.
    fn describe_unseen_frames(
        frame_count: usize,
        kind: &str,
        (update_count, unit): (usize, &str),
        duration: Duration,
    ) -> Option<String> {
        if update_count < 2 || frame_count <= Self::FRAME_PER_UPDATE_LIMIT * update_count {
            return None;
        }

        let seconds = duration.as_secs_f64();
        let rate = f64::from(u32::try_from(update_count).unwrap_or(u32::MAX)) / seconds.max(0.001);
        let updates = if unit == Self::GAME_FRAME_UNIT {
            format!("Grey Hack drew {update_count} game frames")
        } else {
            format!("the terminal updated {update_count} times")
        };

        Some(format!(
            "The program drew {frame_count} {kind} in {seconds:.2} s, but {updates} ({rate:.1} a second), so most \
             frames are never seen; wait for the next tic before drawing the next frame."
        ))
    }

    pub fn record(&mut self, frame: Frame) {
        if self.frames.len() == Self::FRAME_LIMIT {
            self.frames.remove(0);
            self.drop_count += 1;
        }

        self.frames.push(frame);
    }

    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }

    pub fn has_images(&self) -> bool {
        self.frames.iter().any(|frame| frame.image.is_some())
    }

    pub fn describe_image_coverage(&self) -> Option<String> {
        let image_count = self
            .frames
            .iter()
            .filter(|frame| frame.image.is_some())
            .count();

        if image_count == 0 || image_count == self.frames.len() {
            return None;
        }

        let (from, to) = self.find_longest_capture_gap();
        let frames = match self.frames.len() - image_count {
            1 => "1 other frame".to_owned(),
            count => format!("{count} other frames"),
        };

        Some(format!(
            "Grey Hack's screenshots cover {image_count} of {} frames. Grey Hack captured no screenshot of {frames} \
             (the longest time without one from {:.2} s to {:.2} s), so they have no image. Frame times and output \
             cover every frame.",
            self.frames.len(),
            from.as_secs_f64(),
            to.as_secs_f64()
        ))
    }

    /// The longest stretch of frames without an image, from the frame before it to the frame after it.
    fn find_longest_capture_gap(&self) -> (Duration, Duration) {
        let mut longest = (Duration::ZERO, Duration::ZERO);
        let mut index = 0;

        while index < self.frames.len() {
            if self.frames[index].image.is_some() {
                index += 1;

                continue;
            }

            let start = index;

            while self
                .frames
                .get(index)
                .is_some_and(|frame| frame.image.is_none())
            {
                index += 1;
            }

            let from = self.frames[start.saturating_sub(1)].time;
            let to = self.frames[index.min(self.frames.len() - 1)].time;

            if to.saturating_sub(from) > longest.1.saturating_sub(longest.0) {
                longest = (from, to);
            }
        }

        longest
    }

    pub fn find_retention_start(&self, first: usize) -> Option<Duration> {
        if first > self.drop_count {
            return None;
        }

        self.frames.first().map(|frame| frame.time)
    }

    pub const fn next_number(&self) -> usize {
        self.drop_count + self.frames.len() + 1
    }

    pub fn list_from(&self, first: usize) -> Vec<(usize, &Frame)> {
        self.frames
            .iter()
            .enumerate()
            .map(|(index, frame)| (self.drop_count + index + 1, frame))
            .filter(|(number, _)| *number >= first)
            .collect()
    }

    fn format_line_limits(&self) -> String {
        let first = self.drop_count + 1;
        let mut widest = (0, first, 1);
        let mut most_tags = (0, first, 1);
        let mut near_limit = Vec::new();

        for (index, frame) in self.frames.iter().enumerate() {
            let number = self.drop_count + index + 1;

            for (line_index, units) in frame
                .rich_lines
                .iter()
                .flat_map(|line| TerminalOutput::new(line).measure_lines())
                .enumerate()
            {
                let line = line_index + 1;

                if units.visible > widest.0 {
                    widest = (units.visible, number, line);
                }

                if units.tags > most_tags.0 {
                    most_tags = (units.tags, number, line);
                }

                if (TerminalOutput::TAG_UNIT_LIMIT - Self::TAG_MARGIN
                    ..=TerminalOutput::TAG_UNIT_LIMIT)
                    .contains(&units.tags)
                {
                    near_limit.push((number, line));
                }
            }
        }

        let mut text = format!(
            "\nPrinted lines over all frames: at most {} visible characters (of {}, frame {} line {}) and {} tag \
             characters (of {}, frame {} line {}); Grey Hack splits a line past either limit.",
            widest.0,
            TerminalOutput::VISIBLE_UNIT_LIMIT,
            widest.1,
            widest.2,
            most_tags.0,
            TerminalOutput::TAG_UNIT_LIMIT,
            most_tags.1,
            most_tags.2
        );

        if let Some(&(frame, line)) = near_limit.first() {
            let _ = write!(
                text,
                "\n{} printed lines are within {} tag characters of the limit, the first frame {frame} line {line}; \
                 a slightly busier frame splits them.",
                near_limit.len(),
                Self::TAG_MARGIN
            );
        }

        text
    }

    fn describe_frame_excess(&self, unit: &str) -> Option<String> {
        let duration = self.frames.last()?.time;
        let show_count: usize = self.frames.iter().map(|frame| frame.show_count).sum();
        let replace_count: usize = self.frames.iter().map(|frame| frame.replace_count).sum();
        let (count, kind) = if show_count > 0 {
            (show_count, "scene frames (`Show` commands)")
        } else {
            (replace_count, "replacing prints")
        };

        Self::describe_unseen_frames(count, kind, (self.frames.len(), unit), duration)
    }

    pub fn format_statistics(&self) -> String {
        self.format_statistics_with("Frames", "frame")
    }

    pub fn format_game_frame_statistics(&self) -> String {
        let mut text = self.format_statistics_with("Game frames", Self::GAME_FRAME_UNIT);
        let print_counts: Vec<usize> = self
            .frames
            .iter()
            .map(|frame| frame.prints)
            .filter(|&prints| prints > 1)
            .collect();

        if let Some(max) = print_counts.iter().max() {
            let _ = write!(
                text,
                "\n{} of {} game frames showed several prints at once, up to {max} in one.",
                print_counts.len(),
                self.frames.len()
            );
        }

        text
    }

    fn format_statistics_with(&self, title: &str, unit: &str) -> String {
        let Some(last) = self.frames.last() else {
            return format!("{title}: none; the program sent no output.");
        };
        let mut text = format!(
            "{title}: {} in {:.2} s",
            self.next_number() - 1,
            last.time.as_secs_f64()
        );
        let intervals: Vec<(usize, Duration)> = self
            .frames
            .windows(2)
            .enumerate()
            .map(|(index, pair)| {
                (
                    self.drop_count + index + 2,
                    pair[1].time.saturating_sub(pair[0].time),
                )
            })
            .collect();

        if let Some(&(number, longest)) = intervals.iter().max_by_key(|(_, interval)| *interval) {
            let mut durations: Vec<Duration> =
                intervals.iter().map(|(_, interval)| *interval).collect();

            durations.sort_unstable();

            let _ = write!(
                text,
                "; interval median {:.3} s, max {:.3} s before {unit} {number} at {:.2} s",
                durations[durations.len() / 2].as_secs_f64(),
                longest.as_secs_f64(),
                self.frames[number - self.drop_count - 1].time.as_secs_f64()
            );
        }

        let mut units: Vec<usize> = self.frames.iter().map(|frame| frame.units).collect();

        units.sort_unstable();

        let _ = write!(
            text,
            ".\nOutput per {unit}: median {} characters, max {}; Grey Hack retains {} per batch.",
            units[units.len() / 2],
            units[units.len() - 1],
            Self::BATCH_LIMIT
        );

        text.push_str(&self.format_line_limits());

        // A final batch can include diagnostics after its frame, which aren't frame construction prints.
        let print_counts: Vec<usize> = self
            .frames
            .iter()
            .take(self.frames.len() - 1)
            .filter(|frame| frame.has_replace && frame.replace_count <= 1 && frame.prints > 1)
            .map(|frame| frame.prints)
            .collect();

        if let Some(note) = self.describe_frame_excess(unit) {
            text.push('\n');
            text.push_str(&note);
        }

        if !print_counts.is_empty() {
            let min = print_counts.iter().min().expect("a print count");
            let max = print_counts.iter().max().expect("a print count");
            let count = if min == max {
                min.to_string()
            } else {
                format!("{min} to {max}")
            };

            let _ = write!(
                text,
                "\nFrame drawing: {count} prints after a replace per frame. Grey Hack sends output every 200 ms \
                 and may show the frame half drawn between these prints; join the rows into one string and print it \
                 once."
            );
        }

        if self.drop_count > 0 {
            let _ = write!(
                text,
                "\nOnly the last {} frames are available; {} earlier ones are omitted.",
                self.frames.len(),
                self.drop_count
            );
        }

        text
    }
}

impl FrameSelection {
    pub const FRAME_LIMIT: usize = 24;
    const MIN_INTERVAL: Duration = Duration::from_millis(10);

    pub fn select<'a>(
        &self,
        frames: &[(usize, &'a Frame)],
        has_images: bool,
    ) -> Vec<(usize, &'a Frame)> {
        if frames.is_empty() {
            return Vec::new();
        }

        let mut indexes: Vec<usize> = match self {
            Self::Count(count) => Self::select_by_count(frames, *count, has_images),
            Self::Interval(interval) => Self::select_by_interval(frames, *interval, has_images),
            Self::Times(times) => Self::select_by_times(frames, times),
        };

        indexes.dedup();

        let skip = indexes.len().saturating_sub(Self::FRAME_LIMIT);

        indexes[skip..].iter().map(|&index| frames[index]).collect()
    }

    /// `frames` must come from `log.list_from(first)`, filtered by the frame window.
    pub fn describe_time_matches(
        &self,
        frames: &[(usize, &Frame)],
        log: &FrameLog,
        first: usize,
    ) -> Vec<String> {
        let Self::Times(times) = self else {
            return Vec::new();
        };
        let Some(&(first_id, first_selectable)) = frames.first() else {
            return Vec::new();
        };
        let log_frames = log.list_from(first);
        let &(oldest_id, oldest) = log_frames.first().unwrap_or(&frames[0]);
        let has_drop = log.find_retention_start(first).is_some();
        let has_images = log.has_images();
        let mut times = times.clone();
        let mut notes = Vec::new();
        let mut frame_groups: Vec<(usize, Vec<Duration>)> = Vec::new();

        times.sort_unstable();
        times.dedup();

        for time in times {
            let index = frames.partition_point(|(_, frame)| frame.time <= time);

            match index.checked_sub(1) {
                None if time < oldest.time && has_drop => notes.push(format!(
                    "{:.2} s is in frames outside retention: only the last {} frames are available, the oldest (#{oldest_id}) at {:.2} s.",
                    time.as_secs_f64(),
                    FrameLog::FRAME_LIMIT,
                    oldest.time.as_secs_f64()
                )),
                None if time < oldest.time => notes.push(format!(
                    "{:.2} s is before the first frame, at {:.2} s.",
                    time.as_secs_f64(),
                    oldest.time.as_secs_f64()
                )),
                None => notes.push(format!(
                    "{:.2} s is before the first frame in the window, #{first_id} at {:.2} s.",
                    time.as_secs_f64(),
                    first_selectable.time.as_secs_f64()
                )),
                Some(index) => match frame_groups.last_mut() {
                    Some((last, group)) if *last == index => group.push(time),
                    _ => frame_groups.push((index, vec![time])),
                },
            }
        }

        for (index, group) in frame_groups {
            let (number, frame) = frames[index];
            let labels: Vec<String> = group
                .iter()
                .map(|time| format!("{:.2} s", time.as_secs_f64()))
                .collect();

            // Frames without images have no cells to label.
            if group.len() > 1 {
                notes.push(format!(
                    "{} show the same frame #{number}.",
                    labels.join(", ")
                ));
            } else if has_images && frame.image.is_none() {
                notes.push(format!("{} shows frame #{number}.", labels[0]));
            }
        }

        notes
    }

    fn select_by_count(frames: &[(usize, &Frame)], count: usize, has_images: bool) -> Vec<usize> {
        let last = frames.len() - 1;
        let candidates: Vec<usize> = (0..frames.len())
            .filter(|&index| !has_images || index == last || frames[index].1.image.is_some())
            .collect();
        let count = count.clamp(1, Self::FRAME_LIMIT).min(candidates.len());

        if count == 1 {
            return vec![last];
        }

        (0..count)
            .map(|step| candidates[step * (candidates.len() - 1) / (count - 1)])
            .collect()
    }

    fn select_by_times(frames: &[(usize, &Frame)], times: &[Duration]) -> Vec<usize> {
        let mut times = times.to_vec();

        times.sort_unstable();

        times
            .into_iter()
            .filter_map(|time| {
                frames
                    .partition_point(|(_, frame)| frame.time <= time)
                    .checked_sub(1)
            })
            .collect()
    }

    fn select_by_interval(
        frames: &[(usize, &Frame)],
        interval: Duration,
        has_images: bool,
    ) -> Vec<usize> {
        let interval = interval.max(Self::MIN_INTERVAL);
        let end = frames[frames.len() - 1].1.time;
        let has_image = |index: usize| frames[index].1.image.is_some();
        let mut indexes = Vec::new();
        let mut tick = frames[0].1.time;
        let mut index = 0;
        let mut interval_start = 0;

        while tick <= end {
            while frames
                .get(index + 1)
                .is_some_and(|(_, frame)| frame.time <= tick)
            {
                index += 1;
            }

            indexes.push(if has_images && !has_image(index) {
                (interval_start..=index)
                    .rev()
                    .find(|&candidate| has_image(candidate))
                    .unwrap_or(index)
            } else {
                index
            });
            interval_start = index + 1;
            tick += interval;
        }

        indexes.push(frames.len() - 1);

        indexes
    }
}
