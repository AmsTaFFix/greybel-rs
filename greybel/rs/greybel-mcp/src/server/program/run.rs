use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::time::Duration;

use greybel_runtime::protocol::{
    BreakpointReport, BreakpointResolution, Exit, GameCapture, GameCaptureFailure, Launch,
    LaunchFailure, StopNotice,
};
use greybel_runtime_client::RuntimeClient;
use greyhack_terminal_video::FrameFeed;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;

const PREPARATION_TIME: Duration = Duration::from_mins(2);
const PREPARATION_POLL: Duration = Duration::from_millis(100);

use super::extension_use::ExtensionUse;
use super::game_frame_metrics::GameFrameMetrics;
use super::input::{InputRequest, ProgramInput};
use super::notices::NoticeContainer;
use super::outcome::Outcome;
use super::screen::{ScreenCapture, VisibleFrame};
use super::window::{WindowDriverTask, WindowPage};

type ExitFuture = Pin<Box<dyn Future<Output = Result<Exit, LaunchFailure>>>>;

pub struct ProgramRuntime {
    pub(super) runtime: RuntimeClient,
    pub(super) stops: UnboundedReceiver<StopNotice>,
    pub(super) screen: Rc<RefCell<ScreenCapture>>,
    pub(super) input: Rc<ProgramInput>,
    pub(super) input_requests: Option<UnboundedReceiver<InputRequest>>,
    pub(super) notices: Rc<RefCell<NoticeContainer>>,
    pub(super) window: Rc<WindowPage>,
    pub(super) window_task: WindowDriverTask,
}

impl ProgramRuntime {
    pub fn attach_frame_feed(&self, feed: FrameFeed) {
        self.screen.borrow_mut().frames.attach_feed(feed);
    }

    pub const fn runtime(&self) -> &RuntimeClient {
        &self.runtime
    }

    pub fn launch(self, launch: &Launch<'_>) -> ProgramRun {
        self.input.start_now();

        ProgramRun {
            exit: Box::pin(self.runtime.launch(launch)),
            runtime: self.runtime,
            stops: self.stops,
            screen: self.screen,
            input: self.input,
            input_requests: self.input_requests,
            notices: self.notices,
            window: self.window,
            _window_task: self.window_task,
            game_capture: launch.game_capture,
        }
    }
}

pub struct ProgramRun {
    pub(super) runtime: RuntimeClient,
    pub(super) exit: ExitFuture,
    pub(super) stops: UnboundedReceiver<StopNotice>,
    pub(super) screen: Rc<RefCell<ScreenCapture>>,
    pub(super) input: Rc<ProgramInput>,
    pub(super) input_requests: Option<UnboundedReceiver<InputRequest>>,
    pub(super) notices: Rc<RefCell<NoticeContainer>>,
    pub(super) window: Rc<WindowPage>,
    _window_task: WindowDriverTask,
    game_capture: Option<GameCapture>,
}

pub enum ProgramEvent {
    Exit(Result<Exit, LaunchFailure>),
    Stop(StopNotice),
    Input(InputRequest),
    Deadline,
}

impl ProgramRun {
    pub const fn runtime(&self) -> &RuntimeClient {
        &self.runtime
    }

    pub async fn next_event(&mut self, deadline: Instant) -> ProgramEvent {
        let input_request = async {
            match &mut self.input_requests {
                Some(requests) => requests.recv().await,
                None => std::future::pending().await,
            }
        };

        tokio::select! {
            exit = &mut self.exit => ProgramEvent::Exit(exit),
            Some(notice) = self.stops.recv() => ProgramEvent::Stop(notice),
            Some(request) = input_request => ProgramEvent::Input(request),
            () = tokio::time::sleep_until(deadline) => ProgramEvent::Deadline,
        }
    }

    pub async fn terminate(&mut self) -> Result<Exit, LaunchFailure> {
        self.runtime.terminate();

        (&mut self.exit).await
    }

    /// World and asset preparation may take up to `PREPARATION_TIME` beyond `timeout`.
    pub async fn finish(mut self, timeout: Duration) -> Outcome {
        let preparation_deadline = Instant::now() + timeout + PREPARATION_TIME;

        loop {
            let deadline = self.input.program_start().map_or_else(
                || preparation_deadline.min(Instant::now() + PREPARATION_POLL),
                |start| start + timeout,
            );

            match self.next_event(deadline).await {
                ProgramEvent::Exit(exit) => {
                    return self.create_final_outcome_with_image(exit, false).await;
                }
                ProgramEvent::Stop(_) => self.runtime.resume(),
                ProgramEvent::Input(request) => request.cancel(),
                ProgramEvent::Deadline
                    if Instant::now()
                        < self
                            .input
                            .program_start()
                            .map_or(preparation_deadline, |start| start + timeout) => {}
                ProgramEvent::Deadline => {
                    let exit = self.terminate().await;

                    return self.create_final_outcome_with_image(exit, true).await;
                }
            }
        }
    }

    pub async fn capture_game_image(
        &self,
        width: u32,
        height: u32,
    ) -> Option<Result<Vec<u8>, String>> {
        self.game_capture.as_ref()?;

        Some(
            self.runtime
                .capture_game_terminal(width, height)
                .await
                .map(|image| image.png.0)
                .map_err(|failure| match failure {
                    GameCaptureFailure::Unavailable { message } => message,
                }),
        )
    }

    pub async fn capture_game_screen(
        &self,
        width: u32,
        height: u32,
    ) -> (Option<Result<Vec<u8>, String>>, Option<VisibleFrame>) {
        let before = self.screen.borrow().find_visible_frame();
        let image = self.capture_game_image(width, height).await;
        let after = self.screen.borrow().find_visible_frame();

        (
            image,
            before
                .zip(after)
                .filter(|(before, after)| before.number == after.number)
                .map(|(before, _)| before),
        )
    }

    async fn create_final_outcome_with_image(
        &self,
        exit: Result<Exit, LaunchFailure>,
        is_timeout: bool,
    ) -> Outcome {
        let (game_image, screenshot_frame) = match self.game_capture {
            Some(capture) => {
                self.capture_game_screen(capture.width, capture.height)
                    .await
            }
            None => (None, None),
        };
        let mut outcome = self.create_final_outcome(exit, is_timeout);

        outcome.game_image = game_image.map(Box::new);
        // Grey Hack prints a failure into its terminal after the program's output.
        outcome.screenshot_frame =
            screenshot_frame.filter(|_| !matches!(outcome.exit, Ok(Exit::Crash { .. })));

        outcome
    }

    pub fn create_final_outcome(
        &self,
        exit: Result<Exit, LaunchFailure>,
        is_timeout: bool,
    ) -> Outcome {
        let mut outcome = self.create_outcome(exit, is_timeout);

        let mut screen = self.screen.borrow_mut();

        outcome.frames = screen.frames.take_log();
        outcome.game_frame_metrics = screen.frames.take_game_frame_metrics();
        outcome.function_profile = self.notices.borrow_mut().function_profile.take();
        outcome.line_profile = self.notices.borrow_mut().line_profile.take();

        outcome
    }

    pub fn take_line_messages(&self, uri: &str, line: u32) -> Vec<String> {
        let mut notices = self.notices.borrow_mut();
        let (selection, others) = std::mem::take(&mut notices.line_messages)
            .into_iter()
            .partition(|(message_uri, message_line, _)| {
                message_uri == uri && *message_line == line
            });

        notices.line_messages = others;

        selection.into_iter().map(|(_, _, text)| text).collect()
    }

    pub fn take_breakpoint_resolutions(&self) -> Vec<BreakpointResolution<'static>> {
        std::mem::take(&mut self.notices.borrow_mut().breakpoint_resolutions)
    }

    pub fn take_breakpoint_reports(&self) -> Vec<BreakpointReport<'static>> {
        std::mem::take(&mut self.notices.borrow_mut().breakpoint_reports)
    }

    pub fn screen(&self) -> std::cell::Ref<'_, ScreenCapture> {
        self.screen.borrow()
    }

    pub fn notify_changes_to(&self, changes: std::sync::Arc<tokio::sync::Notify>) {
        self.screen.borrow_mut().text.notify_changes_to(changes);
    }

    pub fn input(&self) -> &ProgramInput {
        &self.input
    }

    pub fn window(&self) -> &WindowPage {
        &self.window
    }

    pub fn create_outcome(&self, exit: Result<Exit, LaunchFailure>, is_timeout: bool) -> Outcome {
        self.screen.borrow_mut().frames.detach_feed();

        let screen = self.screen.borrow();
        let mut notices = self.notices.borrow_mut();

        Outcome {
            screen: screen.text.text(),
            rich_lines: screen.text.rich.lines().to_vec(),
            region_layout: screen.text.rich.scene_model().region_layout(),
            excess_units: screen.excess_units,
            extension_use: ExtensionUse {
                memory_bytes: screen.text.rich.scene_model().memory(),
                ..screen.extension_use.clone()
            },
            exit,
            is_timeout,
            hook_version_warning: notices.hook_version_warning.take(),
            messages: {
                let line_messages = std::mem::take(&mut notices.line_messages);
                let mut messages = std::mem::take(&mut notices.messages);

                messages.extend(line_messages.into_iter().map(|(_, _, text)| text));

                messages
            },
            pack_notes: std::mem::take(&mut notices.pack_notes),
            frames: None,
            game_image: None,
            screenshot_frame: None,
            function_profile: None,
            game_frame_metrics: GameFrameMetrics::new(),
            window_cover: notices.window_cover.take(),
            line_profile: None,
            key_deliveries: self.input.format_deliveries(),
            key_clock_failure: self.input.describe_clock_failure(),
            window: self.window.create_report(),
        }
    }
}
