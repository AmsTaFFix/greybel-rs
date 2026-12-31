use std::time::Duration;

use greyhack_terminal_video::{FrameSelection, FrameWindow};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{ImageDetail, OptionalText, RequestError};
use crate::server::program::FrameSheetConfig;

/// Frames to show; a frame is the terminal after one output batch.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FramesRequest {
    /// Number of frames spread evenly, the first and the last included: default 6, at most 24.
    pub count: Option<usize>,
    /// Instead of `count`: the latest frame of every interval of this many seconds, and the last frame; at most 24.
    pub every_seconds: Option<f64>,
    /// Instead of `count` or `every_seconds`: the frames on screen at these times in seconds since the program
    /// started; at most 24.
    pub at_seconds: Option<Vec<f64>>,
    /// Selects only frames recorded at or after this many seconds since the program started.
    pub from_seconds: Option<f64>,
    /// Selects only frames recorded at or before this many seconds since the program started.
    pub to_seconds: Option<f64>,
    /// Returns each frame as its own image instead of one contact sheet with all of them.
    #[serde(default)]
    pub separate: bool,
    /// Saves every selected frame as a full-resolution PNG in this folder, relative to the current folder.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub folder: Option<String>,
    /// Saves the contact sheet of the selected frames as one PNG at this path, relative to the current folder.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub sheet_path: Option<String>,
    /// Lists how many pixels and which pixel rows change between consecutive selected frames, and marks flicker.
    #[serde(default)]
    pub changes: bool,
    /// Draws the program's script window to the right of the terminal in each frame, as it was on screen then.
    #[serde(default)]
    pub windows: bool,
}

impl FramesRequest {
    const COUNT: usize = 6;

    pub fn resolve_config(&self, images: ImageDetail) -> Result<FrameSheetConfig, RequestError> {
        if images == ImageDetail::Files
            && self.folder.is_none()
            && self.sheet_path.is_none()
            && !self.changes
        {
            return Err(RequestError::FrameFileRequirement);
        }

        Ok(FrameSheetConfig {
            selection: self.resolve_selection()?,
            window: self.resolve_window()?,
            is_separate: self.separate,
            is_change_report: self.changes,
            has_windows: self.windows,
            folder: self.folder.clone().map(Into::into),
            sheet_path: self.sheet_path.clone().map(Into::into),
        })
    }

    fn resolve_window(&self) -> Result<FrameWindow, RequestError> {
        let parse = |seconds: Option<f64>| {
            seconds
                .map(Duration::try_from_secs_f64)
                .transpose()
                .map_err(|_| RequestError::FrameWindow)
        };
        let window = FrameWindow {
            from: parse(self.from_seconds)?,
            to: parse(self.to_seconds)?,
        };

        match (window.from, window.to) {
            (Some(from), Some(to)) if from > to => Err(RequestError::FrameWindow),
            _ => Ok(window),
        }
    }

    fn resolve_selection(&self) -> Result<FrameSelection, RequestError> {
        let modes = usize::from(self.count.is_some())
            + usize::from(self.every_seconds.is_some())
            + usize::from(self.at_seconds.is_some());

        if modes > 1 {
            return Err(RequestError::FrameSelection);
        }

        if let Some(times) = &self.at_seconds {
            if times.is_empty() {
                return Err(RequestError::FrameSelection);
            }

            let times: Result<Vec<Duration>, _> = times
                .iter()
                .map(|seconds| Duration::try_from_secs_f64(*seconds))
                .collect();

            return times
                .map(FrameSelection::Times)
                .map_err(|_| RequestError::FrameSelection);
        }

        match (self.count, self.every_seconds) {
            (_, Some(seconds)) if seconds.is_finite() && seconds > 0.0 => {
                Ok(FrameSelection::Interval(Duration::from_secs_f64(seconds)))
            }
            (_, Some(_)) => Err(RequestError::FrameSelection),
            (count, None) => Ok(FrameSelection::Count(count.unwrap_or(Self::COUNT))),
        }
    }
}
