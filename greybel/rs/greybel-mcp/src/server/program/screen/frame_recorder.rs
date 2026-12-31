use std::time::{Duration, Instant};

use greybel_io::{PrintOptions, TerminalUpdate};
use greyhack_terminal_text::RgbaImage;
use greyhack_terminal_video::{Frame, FrameFeed, FrameLog};

use super::terminal_text::TerminalText;
use crate::server::program::game_frame_metrics::GameFrameMetrics;

pub struct FrameRecorder {
    log: Option<FrameLog>,
    feed: Option<FrameFeed>,
    open_frame: PendingFrame,
    game_frame_metrics: GameFrameMetrics,
    start: Instant,
    has_game_report: bool,
}

#[derive(Debug, Default)]
pub struct PendingFrame {
    /// UTF-16 units of the text the program printed.
    pub units: usize,
    pub prints: usize,
    pub replace_count: usize,
    pub show_count: usize,
    pub excess_units: usize,
    pub has_command_lines: bool,
}

impl FrameRecorder {
    pub fn new() -> Self {
        Self {
            log: None,
            feed: None,
            open_frame: PendingFrame::default(),
            game_frame_metrics: GameFrameMetrics::new(),
            start: Instant::now(),
            has_game_report: false,
        }
    }

    pub fn enable_log(&mut self) {
        self.log = Some(FrameLog::default());
    }

    pub const fn log(&self) -> Option<&FrameLog> {
        self.log.as_ref()
    }

    pub const fn take_log(&mut self) -> Option<FrameLog> {
        self.log.take()
    }

    pub fn take_game_frame_metrics(&mut self) -> GameFrameMetrics {
        std::mem::take(&mut self.game_frame_metrics)
    }

    pub fn latest_number(&self) -> Option<usize> {
        self.log
            .as_ref()
            .map(FrameLog::next_number)
            .filter(|&next| next > 1)
            .map(|next| next - 1)
    }

    pub fn attach_feed(&mut self, feed: FrameFeed) {
        self.feed = Some(feed);
    }

    pub fn detach_feed(&mut self) {
        self.feed = None;
    }

    /// Frame times start after runtime and world initialization.
    pub fn start_clock(&mut self) {
        self.start = Instant::now();
    }

    pub const fn open_frame_mut(&mut self) -> &mut PendingFrame {
        &mut self.open_frame
    }

    pub fn duration_since_start(&self) -> Duration {
        self.start.elapsed()
    }

    pub fn find_latest_game_frame(&self) -> Option<(usize, &Frame)> {
        let log = self.log.as_ref()?;
        let frame = log.frames().last()?;

        (self.has_game_report && self.open_frame.prints == 0)
            .then(|| (log.next_number() - 1, frame))
    }

    pub fn record(&mut self, update: &TerminalUpdate, text: &TerminalText) -> PendingFrame {
        let output = std::mem::take(&mut self.open_frame);
        let game_frame = update.game_frame.as_ref();

        if let Some(game_frame) = game_frame {
            self.game_frame_metrics.add(game_frame);
        }

        if self.log.is_none() && self.feed.is_none() {
            return output;
        }

        self.has_game_report = game_frame.is_some();

        let (prints, has_replace) = match update.prints {
            Some(prints) => (
                usize::try_from(prints).unwrap_or(usize::MAX),
                update.replacement.unwrap_or(false),
            ),
            None => (output.prints, output.replace_count > 0),
        };
        let frame = Frame {
            time: self.start.elapsed(),
            rich_lines: text.rich.lines().to_vec(),
            units: output.units,
            prints,
            has_replace,
            replace_count: output.replace_count,
            show_count: output.show_count,
            work_time: update.work_microseconds.map(Duration::from_micros),
            layout_time: game_frame
                .and_then(|frame| frame.layout_microseconds)
                .map(Duration::from_micros),
            image: game_frame
                .and_then(|frame| frame.png.as_ref())
                .and_then(|png| RgbaImage::decode_png(&png.0).ok()),
            region_layout: text.rich.scene_model().region_layout(),
        };

        if let Some(feed) = &self.feed {
            feed.publish(frame.clone());
        }

        if let Some(log) = &mut self.log {
            log.record(frame);
        }

        output
    }
}

impl PendingFrame {
    pub fn add_print(&mut self, original: &str, options: PrintOptions) {
        self.units += original.encode_utf16().count();
        self.prints += 1;
        self.replace_count += usize::from(options.replace);
    }
}
