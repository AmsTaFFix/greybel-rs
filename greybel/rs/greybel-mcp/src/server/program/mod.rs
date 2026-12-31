mod command_log;
mod environment;
mod extension_use;
mod frame_sheet;
mod function_profile;
mod game_frame_metrics;
mod image_file;
mod input;
mod inspection;
mod key_delivery;
mod line_profile;
mod notices;
mod outcome;
mod pack_notes;
mod report;
mod run;
mod screen;
mod stop_report;
mod window;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

pub use environment::{RuntimeEnvironment, ServerRuntime};
pub use extension_use::ExtensionUse;
pub use frame_sheet::{FrameScreenshot, FrameSheet, FrameSheetConfig};
pub use function_profile::{FrameWork, FunctionProfileTable};
pub use game_frame_metrics::GameFrameMetrics;
use greybel_documents::{PathResolution, Uri};
use greybel_documents_fs_provider::FsProvider;
use greybel_io::{GuiHost, Io, Key};
use greybel_project::LaunchTarget;
use greybel_runtime::protocol::{
    Environment, GameCapture, Launch, LaunchFailure, PROFILE_FUNCTIONS, PROFILE_LINES, TerminalArea,
};
use greybel_runtime_client::{RuntimeClient, RuntimeWorld};
use greyhack_script_window::{ScheduleDriver, WindowEventClock, WindowEventEntry, WindowSchedule};
use greyhack_terminal_text::{LineLimits, LineSplitRule};
use image_file::PngFile;
use input::ScreenStdin;
pub use input::{InputKind, InputReply, InputRequest, ProgramInput};
pub use inspection::{ImageComparisonRequest, TerminalInspection};
pub use key_delivery::KeyDeliveryLog;
pub use line_profile::LineProfileTable;
use notices::NoticeContainer;
pub use outcome::Outcome;
use pack_notes::PackNoteLog;
use report::ProgramReport;
pub use run::{ProgramEvent, ProgramRun, ProgramRuntime};
use screen::ScreenStdout;
pub use screen::{ScreenCapture, ScreenPosition, TerminalText, VisibleFrame};
pub use stop_report::{StopReport, WatchOptions};
pub use window::{WindowEventRecord, WindowPage, WindowReport};

use crate::server::request::{RequestError, RequestProject};

#[derive(Debug, Clone, Copy)]
pub struct KeyPress {
    pub time: Duration,
    pub duration: Duration,
    pub key: Key,
}

#[derive(Debug, Clone, Copy)]
pub struct PollKeyPress {
    /// From 1.
    pub first_poll: u32,
    pub poll_count: u32,
    pub key: Key,
}

impl PollKeyPress {
    pub const fn contains(&self, poll: u32) -> bool {
        poll >= self.first_poll && poll - self.first_poll < self.poll_count
    }

    pub const fn last_poll(&self) -> u32 {
        self.first_poll
            .saturating_add(self.poll_count.saturating_sub(1))
    }
}

#[derive(Debug, Clone, Default)]
pub struct KeySchedule {
    pub presses: Vec<KeyPress>,
    pub poll_presses: Vec<PollKeyPress>,
    pub clock_start: KeyClockStart,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum KeyClockStart {
    #[default]
    ProgramStart,
    FirstOutput,
    OutputText(String),
}

#[derive(Clone)]
pub struct Program {
    pub launch: Launch<'static>,
    pub memory: BTreeMap<Uri, String>,
    pub input: Vec<String>,
    pub keys: KeySchedule,
    pub windows: ScheduleDriver,
    pub split_rule: LineSplitRule,
    pub is_interactive: bool,
    pub has_frame_log: bool,
}

impl Program {
    pub const MAX_TIMEOUT: Duration = Duration::from_secs(120);
    pub const TIMEOUT: Duration = Duration::from_secs(10);

    pub fn create_split_rule(limits: Option<&greybel_project::LineLimits>) -> LineSplitRule {
        limits.map_or(LineSplitRule::Game, |limits| {
            LineSplitRule::Limits(LineLimits::new(
                limits.text_per_line as usize,
                limits.tags_per_line.map(|limit| limit as usize),
            ))
        })
    }

    pub fn resolve_timeout(seconds: Option<f64>) -> Duration {
        seconds
            .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
            .map_or(Self::TIMEOUT, Duration::from_secs_f64)
            .min(Self::MAX_TIMEOUT)
    }

    pub fn new(
        project: &RequestProject,
        (entry, memory): (Uri, BTreeMap<Uri, String>),
        place: LaunchTarget,
        variables: BTreeMap<String, String>,
        input: Vec<String>,
        debug: bool,
    ) -> Self {
        let mut project = project.clone();

        project.run_variables.extend(variables);

        Self {
            launch: project.launch(&entry, place, debug),
            memory,
            input,
            keys: KeySchedule::default(),
            windows: ScheduleDriver::new(&WindowSchedule::default(), WindowEventClock::default()),
            is_interactive: false,
            has_frame_log: false,
            split_rule: Self::create_split_rule(project.manifest.run.line_limits.as_ref()),
        }
    }

    #[must_use]
    pub fn with_keys(mut self, keys: KeySchedule) -> Self {
        self.keys = keys;

        self
    }

    /// Grey Hack does not report program reads, so `at_wait` is simulation-only.
    pub fn with_window_events(
        mut self,
        window_events: &[WindowEventEntry],
        window_events_from: &WindowEventClock,
    ) -> Result<Self, RequestError> {
        let schedule = WindowSchedule::parse(window_events)?;

        if self.is_game() && schedule.has_reads() {
            return Err(RequestError::GameWindowRead);
        }

        self.windows = ScheduleDriver::new(&schedule, window_events_from.clone());
        self.launch.gui_reads = schedule.has_reads().then_some(true);

        Ok(self)
    }

    pub const fn is_game(&self) -> bool {
        matches!(self.launch.environment, Environment::Game { .. })
    }

    #[must_use]
    pub fn with_function_profile(mut self) -> Self {
        self.launch.profile = Some(self.launch.profile.unwrap_or(0) | PROFILE_FUNCTIONS);

        self
    }

    #[must_use]
    pub fn with_line_profile(mut self) -> Self {
        self.launch.profile = Some(self.launch.profile.unwrap_or(0) | PROFILE_LINES);

        self
    }

    #[must_use]
    pub const fn with_pause_control(mut self) -> Self {
        self.launch.pausable = Some(true);

        self
    }

    /// Grey Hack lays out an in-game run's hidden terminal at its capture size, or its new terminal window without
    /// a capture.
    #[must_use]
    pub fn with_terminal_size(mut self, width: u32, height: u32) -> Self {
        let frames = self
            .launch
            .game_capture
            .is_some_and(|capture| capture.frames);

        self.launch.terminal_size = Some(TerminalArea { width, height });

        self.with_game_capture(width, height, frames)
    }

    #[must_use]
    pub fn with_game_capture(mut self, width: u32, height: u32, frames: bool) -> Self {
        if matches!(self.launch.environment, Environment::Game { .. }) {
            self.launch.game_capture = Some(GameCapture {
                width,
                height,
                frames,
            });
        }

        self
    }

    #[must_use]
    pub const fn with_frame_log(mut self) -> Self {
        self.has_frame_log = true;

        self
    }

    #[must_use]
    pub const fn with_interactive_input(mut self) -> Self {
        self.is_interactive = true;

        self
    }

    pub fn seed(&self) -> Option<&str> {
        match &self.launch.environment {
            Environment::Mock { seed, .. } => Some(seed),
            Environment::Game { .. } => None,
        }
    }

    pub fn describe_variables(&self) -> Option<String> {
        RequestProject::describe_variables(&self.launch.variables, "run")
    }

    pub fn format_world(&self, environment: &RuntimeEnvironment) -> String {
        match &self.launch.environment {
            Environment::Mock { seed, .. } => match &environment.world {
                RuntimeWorld::Service(_) => format!("World: seed {seed:?} (shared)."),
                RuntimeWorld::Private(_) => format!("World: seed {seed:?} (private)."),
                RuntimeWorld::Address(address) => {
                    format!("World: seed {seed:?} (server {address}).")
                }
            },
            Environment::Game { .. } => "World: Grey Hack single-player.".to_owned(),
        }
    }

    pub async fn start_runtime(
        &self,
        source: &ServerRuntime,
    ) -> Result<ProgramRuntime, LaunchFailure> {
        let is_game = matches!(self.launch.environment, Environment::Game { .. });
        let mut capture = ScreenCapture::new(self.split_rule);

        capture
            .text
            .rich
            .set_extension_active(self.launch.has_terminal_extension());
        capture.text.rich.set_failure_visible(!is_game);

        if self.has_frame_log {
            capture.frames.enable_log();
        }

        let screen = Rc::new(RefCell::new(capture));
        let notices = Rc::new(RefCell::new(NoticeContainer::default()));
        let (requests, input_requests) = if self.is_interactive {
            let (requests, receiver) = tokio::sync::mpsc::unbounded_channel();

            (Some(requests), Some(receiver))
        } else {
            (None, None)
        };
        let input = Rc::new(ProgramInput::new(
            self.input.clone(),
            self.keys.clone(),
            requests,
            is_game,
        ));
        let (stops, stop_receiver) = tokio::sync::mpsc::unbounded_channel();
        let window = WindowPage::new(self.windows.clone(), is_game);
        let mut io = Io::new(
            Rc::new(ScreenStdout {
                screen: Rc::clone(&screen),
                input: Rc::clone(&input),
                window: Rc::clone(&window),
                is_game,
            }),
            Rc::new(ScreenStdin {
                screen: Rc::clone(&screen),
                input: Rc::clone(&input),
                down_key: RefCell::new(None),
                active_keys: RefCell::default(),
            }),
        );

        io.gui = Rc::clone(&window) as Rc<dyn GuiHost>;

        let window_task = window.spawn_driver();
        let runtime = RuntimeClient::start(
            &source.launcher,
            &source.world,
            self.seed(),
            io,
            self.create_documents(),
            Rc::new(ProgramReport {
                input: Rc::clone(&input),
                screen: Rc::clone(&screen),
                stops,
                notices: Rc::clone(&notices),
                pack_notes: Rc::clone(&source.pack_notes),
                window: Rc::clone(&window),
            }),
        )
        .await
        .map_err(|error| LaunchFailure::Unreachable {
            message: error.to_string(),
        })?;

        Ok(ProgramRuntime {
            runtime,
            stops: stop_receiver,
            screen,
            input,
            input_requests,
            notices,
            window,
            window_task,
        })
    }

    pub async fn start(self, source: &ServerRuntime) -> Result<ProgramRun, LaunchFailure> {
        let runtime = self.start_runtime(source).await?;

        Ok(runtime.launch(&self.launch))
    }

    fn create_documents(&self) -> FsProvider {
        let folder = self
            .launch
            .root
            .as_deref()
            .and_then(|root| Uri::parse(root).ok())
            .or_else(|| {
                Uri::parse(&self.launch.entry)
                    .ok()
                    .and_then(|entry| entry.dirname().ok())
            });

        FsProvider::new(PathResolution::new(Vec::<String>::new()).with_folders(folder))
            .with_memory(Arc::new(self.memory.clone()))
    }

    /// The timeout starts with the program, after the runtime, the world and the assets are ready, so it bounds only
    /// program execution.
    pub async fn run(self, source: &ServerRuntime, timeout: Duration) -> Outcome {
        match self.start(source).await {
            Ok(run) => run.finish(timeout).await,
            Err(failure) => Outcome::from_launch_failure(failure),
        }
    }
}
