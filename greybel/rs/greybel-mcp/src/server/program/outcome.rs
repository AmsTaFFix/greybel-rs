use std::fmt::Write as _;
use std::time::Duration;

use greybel_runtime::protocol::{Exit, GameWindowCover, LaunchFailure};
use greyhack_terminal_video::{FrameLog, RegionLayout};

use super::command_log::CommandLog;
use super::{
    ExtensionUse, FunctionProfileTable, GameFrameMetrics, LineProfileTable, VisibleFrame,
    WindowReport,
};
use crate::server::request::{HookVersionWarning, Location};

pub struct Outcome {
    pub screen: String,
    pub rich_lines: Vec<String>,
    pub region_layout: RegionLayout,
    pub excess_units: usize,
    pub extension_use: ExtensionUse,
    pub exit: Result<Exit, LaunchFailure>,
    pub is_timeout: bool,
    pub hook_version_warning: Option<HookVersionWarning>,
    pub messages: Vec<String>,
    pub pack_notes: Vec<String>,
    pub frames: Option<FrameLog>,
    pub game_image: Option<Box<Result<Vec<u8>, String>>>,
    pub screenshot_frame: Option<VisibleFrame>,
    pub function_profile: Option<FunctionProfileTable>,
    pub line_profile: Option<LineProfileTable>,
    pub game_frame_metrics: GameFrameMetrics,
    pub window_cover: Option<GameWindowCover>,
    pub key_deliveries: Option<String>,
    pub key_clock_failure: Option<String>,
    pub window: Option<WindowReport>,
}

impl Outcome {
    pub const fn from_launch_failure(failure: LaunchFailure) -> Self {
        Self {
            screen: String::new(),
            rich_lines: Vec::new(),
            region_layout: RegionLayout::new(),
            excess_units: 0,
            extension_use: ExtensionUse {
                has_command_lines: false,
                memory_bytes: 0,
                overfull_update_count: 0,
                command_log: CommandLog::new(),
            },
            exit: Err(failure),
            is_timeout: false,
            hook_version_warning: None,
            messages: Vec::new(),
            pack_notes: Vec::new(),
            frames: None,
            game_image: None,
            screenshot_frame: None,
            function_profile: None,
            line_profile: None,
            game_frame_metrics: GameFrameMetrics::new(),
            window_cover: None,
            key_deliveries: None,
            key_clock_failure: None,
            window: None,
        }
    }

    pub fn describe_window_cover(&self) -> Option<String> {
        self.window_cover
            .as_ref()
            .and_then(GameWindowCover::describe)
    }

    pub fn format_summary(&self, timeout: Duration) -> Result<String, &LaunchFailure> {
        let mut text = match &self.exit {
            Ok(Exit::Completion) => "The program completed.".to_owned(),
            Ok(Exit::Termination) if self.is_timeout => format!(
                "The program was terminated after {} seconds.",
                timeout.as_secs_f64()
            ),
            Ok(Exit::Termination) => "The program was terminated.".to_owned(),
            Ok(Exit::Crash { message, stack }) => {
                let mut text = format!("The program failed: {message}");

                for location in stack {
                    let _ = write!(
                        text,
                        "\n  at {}",
                        Location {
                            uri: &location.uri,
                            line: location.line,
                            character: location.character,
                        }
                    );
                }

                text
            }
            Err(failure) => return Err(failure),
        };

        if let Some(warning) = &self.hook_version_warning {
            let _ = write!(text, "\n{warning}");
        }

        if let Some(note) = self.extension_use.command_log.describe_missing_lines() {
            let _ = write!(text, "\n{note}");
        }

        for message in self.pack_notes.iter().chain(&self.messages) {
            let _ = write!(text, "\n{message}");
        }

        Ok(text)
    }
}
