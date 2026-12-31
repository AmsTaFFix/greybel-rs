use std::fmt::Write as _;

use greyhack_terminal_video::FrameLog;

use super::GameEstimate;

pub struct FrameWorkList<'a> {
    frames: &'a FrameLog,
}

impl<'a> FrameWorkList<'a> {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    const CHART_WIDTH: usize = 100;
    const ROW_LENGTH: usize = 10;

    pub const fn new(frames: &'a FrameLog) -> Self {
        Self { frames }
    }

    pub fn format(&self) -> String {
        let works: Vec<(usize, f64)> = self
            .frames
            .list_from(1)
            .into_iter()
            .filter_map(|(number, frame)| {
                Some((number, GameEstimate::to_milliseconds(frame.work_time?)))
            })
            .collect();

        if works.is_empty() {
            return "\nWork of each frame: none measured.".to_owned();
        }

        let max = works.iter().map(|&(_, work)| work).fold(0.0_f64, f64::max);
        let mut text = format!(
            "\nWork of each frame in ms, by frame number; the chart scales to the maximum of {max:.2} ms:"
        );

        for chunk in works.chunks(Self::CHART_WIDTH) {
            let chart: String = chunk
                .iter()
                .map(|&(_, work)| Self::select_bar(work, max))
                .collect();
            let _ = write!(
                text,
                "\n  #{}–#{}: {chart}",
                chunk[0].0,
                chunk[chunk.len() - 1].0
            );
        }

        for chunk in works.chunks(Self::ROW_LENGTH) {
            let values: Vec<String> = chunk
                .iter()
                .map(|&(_, work)| format!("{work:.2}"))
                .collect();
            let _ = write!(
                text,
                "\n  #{}–#{}: {}",
                chunk[0].0,
                chunk[chunk.len() - 1].0,
                values.join(" ")
            );
        }

        text
    }

    fn select_bar(work: f64, max: f64) -> char {
        if max <= 0.0 {
            return Self::BARS[0];
        }

        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a ratio from 0 to 1 scaled to the 8 bars"
        )]
        let index = ((work / max) * 7.0).round() as usize;

        Self::BARS[index.min(Self::BARS.len() - 1)]
    }
}
