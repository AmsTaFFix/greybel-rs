use std::fmt::Write as _;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use greybel_io::Echo;
use rmcp::model::ContentBlock;

use super::super::command::SessionReply;
use super::{ProgramSession, ProgramState};
use crate::server::program::{
    FrameScreenshot, FrameSheet, FrameSheetConfig, InputKind, InputRequest, StopReport,
    TerminalInspection, TerminalText,
};
use crate::server::request::{LaunchFailureText, Location, TerminalDetail};

impl ProgramSession {
    pub(super) fn format_summary(&self) -> String {
        match &self.state {
            ProgramState::Execution => "is running.".to_owned(),
            ProgramState::PauseRequest => {
                "pause was requested; the program has not stopped yet.".to_owned()
            }
            ProgramState::InputRequest(request) => Self::format_input_request(request),
            ProgramState::Stop(_) if self.is_repl_ready() => {
                "is ready: evaluate code with session_evaluate.".to_owned()
            }
            ProgramState::Stop(notice) => {
                let place = notice.location.as_ref().map_or_else(
                    || "an unknown location".to_owned(),
                    |location| {
                        Location {
                            uri: &location.uri,
                            line: location.line,
                            character: location.character,
                        }
                        .to_string()
                    },
                );

                format!(
                    "is stopped at {place} ({}).",
                    StopReport::to_reason_text(notice.reason)
                )
            }
            ProgramState::Exit(outcome) => {
                let mut summary = outcome
                    .format_summary(Duration::ZERO)
                    .unwrap_or_else(|failure| LaunchFailureText(failure).to_string());

                if let Some(note) = outcome.describe_window_cover() {
                    let _ = write!(summary, "\n{note}");
                }

                format!("has ended. {summary}")
            }
        }
    }

    fn format_input_request(request: &InputRequest) -> String {
        let prompt = request.prompt.trim();
        let after = if prompt.is_empty() {
            String::new()
        } else {
            format!(" after the prompt \"{prompt}\"")
        };

        match request.kind {
            InputKind::Line(Echo::Visible) => {
                format!("waits for a line of input{after}: send it with session_input `line`.")
            }
            InputKind::Line(Echo::Masked | Echo::Hidden) => format!(
                "waits for a line of hidden input{after}, such as a password: send it with session_input `line`."
            ),
            InputKind::Key => {
                format!("waits for a key press{after}: send it with session_input `key`.")
            }
        }
    }

    pub(super) async fn report(&mut self, terminal: TerminalDetail) -> SessionReply {
        let id = self.id;
        let mut text = match &self.state {
            ProgramState::Stop(notice) if !self.is_repl_ready() => {
                let details = StopReport::describe(
                    self.program_run.runtime(),
                    notice,
                    &self.watch.expressions,
                    self.watch.include_locals,
                )
                .await;

                format!("Session {id} is stopped {details}")
            }
            _ => format!("Session {id} {}", self.format_summary()),
        };

        if let Some(note) = self.user_note.take() {
            let _ = write!(text, "\n{note}");
        }

        let resolutions =
            StopReport::format_resolutions(self.program_run.take_breakpoint_resolutions());

        if !resolutions.is_empty() {
            let _ = write!(text, "\n{resolutions}");
        }

        if let ProgramState::Exit(outcome) = &self.state {
            if let Some(note) = &outcome.key_clock_failure {
                let _ = write!(text, "\n{note}");
            }

            if let Some(screen) = terminal.select_text(&outcome.screen) {
                let _ = write!(text, "\n\nTerminal:\n{screen}");
            }

            return SessionReply {
                is_final: true,
                ..self.compose_reply(text, false)
            };
        }

        let output = self.output.take_new_output(&self.program_run.screen().text);

        if let Some(output) = terminal.select_text(&output) {
            text.push_str(&output);
        }

        self.compose_reply(text, false)
    }

    pub(super) fn report_status(&self, until_output: Option<&str>) -> SessionReply {
        let has_output_match = until_output.is_some_and(|text| {
            self.output
                .has_new_output_match(&self.program_run.screen().text, text)
        });

        SessionReply {
            contents: Vec::new(),
            has_output_match,
            ..self.compose_reply(String::new(), false)
        }
    }

    pub(super) async fn report_screen(
        &mut self,
        inspection: &TerminalInspection,
        frame_config: Option<FrameSheetConfig>,
    ) -> SessionReply {
        let (width, height) = inspection.pixel_size();
        let (game_image, screenshot_frame) = if inspection.screenshot || frame_config.is_some() {
            self.program_run.capture_game_screen(width, height).await
        } else {
            (None, None)
        };
        let (text, image, choice) = {
            let screen = self.program_run.screen();
            let (sections, image) = inspection.create_contents(
                screen.text.rich.lines(),
                &screen.text.rich.scene_model().region_layout(),
                self.split_rule,
                screen.excess_units,
                game_image.as_ref(),
            );
            let offset = match screen.text.line_offset() {
                0 => String::new(),
                count => format!(
                    " (the latest {} lines; {count} earlier lines were removed)",
                    TerminalText::LINE_LIMIT
                ),
            };
            let choice = frame_config.zip(screen.frames.log()).map(|(config, log)| {
                let sheet = FrameSheet::new(
                    config,
                    self.split_rule,
                    inspection.width,
                    inspection.height,
                    inspection.image_transform,
                );
                let choice = sheet.select_from(
                    log,
                    self.next_frame_number,
                    FrameScreenshot::new(screenshot_frame, game_image.as_ref()),
                );

                self.next_frame_number = log.next_number();

                (sheet, choice)
            });

            (
                match inspection.terminal.select_text(&screen.text.text()) {
                    Some(screen) => format!("Terminal{offset}:\n{screen}{sections}"),
                    None => sections,
                },
                image,
                choice,
            )
        };
        let (mut frame_text, frame_images, has_game_images) = match choice {
            Some((sheet, choice)) => {
                let has_game_images = choice.has_game_images();
                let windows = self.program_run.window().create_report();
                let (text, images) = sheet
                    .create_contents(choice, inspection.images, windows.as_ref())
                    .await;

                (text, images, has_game_images)
            }
            None => (String::new(), Vec::new(), false),
        };

        if !frame_text.is_empty()
            && !has_game_images
            && let Some(Err(reason)) = &game_image
        {
            let _ = write!(frame_text, "\nFrames drawn by the simulator: {reason}");
        }

        let mut contents = vec![ContentBlock::text(format!("{text}{frame_text}"))];

        contents.extend(image);
        contents.extend(frame_images);

        SessionReply {
            contents,
            ..self.compose_reply(String::new(), false)
        }
    }

    pub(super) fn report_window(&self) -> SessionReply {
        let report = match &self.state {
            ProgramState::Exit(outcome) => outcome
                .window
                .as_ref()
                .map(|report| (report.text().to_owned(), report.draw_last_window())),
            _ => self
                .program_run
                .window()
                .create_report()
                .map(|report| (report.text().to_owned(), report.draw_last_window())),
        };
        let Some((text, image)) = report else {
            return self.compose_reply(
                format!("Session {}: the program showed no script window.", self.id),
                false,
            );
        };
        let mut reply = self.compose_reply(format!("Session {}:\n{text}", self.id), false);

        reply
            .contents
            .extend(image.map(|png| ContentBlock::image(STANDARD.encode(png), "image/png")));

        reply
    }

    pub(super) fn refuse(&self, text: &str) -> SessionReply {
        self.compose_reply(format!("{text} Session {} is unchanged.", self.id), true)
    }

    pub(super) fn compose_reply(&self, text: String, is_error: bool) -> SessionReply {
        SessionReply {
            contents: vec![ContentBlock::text(text)],
            is_error,
            is_final: false,
            phase: self.phase(),
            summary: self.format_summary(),
            has_output_match: false,
        }
    }
}
