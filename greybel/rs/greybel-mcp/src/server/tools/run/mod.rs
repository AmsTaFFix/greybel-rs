mod debugger;
mod frame_work;
mod game_estimate;
mod program_group;
mod test_case;
mod work_spread;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use debugger::DebugRun;
use frame_work::FrameWorkList;
pub(in crate::server::tools) use game_estimate::GameEstimate;
use greybel_project::LaunchTarget;
use greybel_runtime::protocol::{Exit, GameWindowCover, LaunchFailure};
use greyhack_script_window::{WindowEventClock, WindowEventEntry};
use program_group::ProgramGroup;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use test_case::TestCase;
use work_spread::WorkSpread;

use crate::server::Server;
use crate::server::program::{FrameScreenshot, FrameSheet, FrameWork, Program, WindowReport};
use crate::server::request::{
    BreakpointRequest, Feature, FramesRequest, ImageDetail, InspectionRequest, KeyClock, KeyInput,
    LaunchFailureText, OptionalText, ProgramSelection, RequestError, RequestProject,
    SourceDocument, TerminalDetail, into_tool_contents,
};

#[derive(Debug, thiserror::Error)]
enum RunError {
    #[error(transparent)]
    Request(#[from] RequestError),
    #[error("{}", LaunchFailureText(failure))]
    Launch { failure: LaunchFailure },
    #[error(
        "Provide from 1 to {} cases, in `cases` and `cases_path` together.",
        TestRunRequest::CASE_LIMIT
    )]
    CaseCount,
    #[error("The cases of {path} can't be read: {message}")]
    CaseFile { path: String, message: String },
    #[error("Provide from 2 to {} `programs`.", RunRequest::PROGRAM_LIMIT)]
    ProgramCount,
    #[error("Give either one program (`code`, `path` or `project`) or `programs`.")]
    ProgramsWithSource,
    #[error("`{field}` belongs to each of `programs`; give it there.")]
    ProgramField { field: &'static str },
    #[error("`{field}` takes one program, not `programs`.")]
    SingleProgramField { field: &'static str },
    #[error(
        "`repeat` takes {} to {} runs of a program without `breakpoints`, `watch` or `max_stops`, and requires \
         `performance`.",
        WorkSpread::MIN_RUN_COUNT,
        WorkSpread::MAX_RUN_COUNT
    )]
    Repeat,
}

into_tool_contents!(RunError);

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RunRequest {
    /// The program: `code`, `path`, or `project` with `entry`.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// 2 to 8 programs started together in one simulated world instead of one program, such as a server and its
    /// client.
    #[serde(default)]
    pub programs: Vec<GroupProgram>,
    /// Lines to stop at; with `breakpoints`, `watch` or `max_stops` the run reports each stop, then continues.
    #[serde(default)]
    pub breakpoints: Vec<BreakpointRequest>,
    /// Expressions evaluated at every stop, such as `count + 1` or `items.len`.
    #[serde(default)]
    pub watch: Vec<String>,
    /// Lists the local variables at each stop; default true.
    pub locals: Option<bool>,
    /// Maximum number of stops to report: default 20, from 1 to 100.
    pub max_stops: Option<u32>,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Greybel features the run enables; omit for all, `[]` for a vanilla Grey Hack terminal.
    pub features: Option<Vec<Feature>>,
    /// Ordered program input lines; exhausted input returns empty lines.
    #[serde(default)]
    pub input: Vec<String>,
    /// With `code` alone, also writes the current project's `build.assets` and `build.pack` upload files into the
    /// world.
    #[serde(default)]
    pub assets: bool,
    /// Key presses for `poll_input` and any-key `user_input`; see skill reference running.md for poll timing and the
    /// key list of the result.
    #[serde(default)]
    pub keys: Vec<KeyInput>,
    /// What `keys` times count from; default `start`.
    #[serde(default)]
    pub keys_from: KeyClock,
    /// A player's actions in the program's script windows (`create_window`), each through the window's client rules.
    #[serde(default)]
    pub window_events: Vec<WindowEventEntry>,
    /// What `window_events` times count from; default `window`, the event's window appearing.
    #[serde(default)]
    pub window_events_from: WindowEventClock,
    /// Simulated-world seed text; defaults to the project's `run.seed`, else `test`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub seed: Option<String>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Execution timeout in seconds, not counting the time stopped: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Runs in Grey Hack single-player instead of the simulator; needs `--allow-game`.
    #[serde(default)]
    pub in_game: bool,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
    /// A report or screenshot of the terminal at the end of the run.
    #[serde(flatten)]
    pub inspection: InspectionRequest,
    /// Adds images of frames, the terminal after each output batch: a contact sheet, or `separate` images.
    pub frames: Option<FramesRequest>,
    /// Adds performance figures: frame intervals and output size, and each function's calls and times.
    #[serde(default)]
    pub performance: bool,
    /// Number of functions in the performance table, by self time: default 15, 0 for all; requires `performance`.
    pub function_limit: Option<u32>,
    /// Counts only the calls and times after the first frame, with each function's time per frame; requires
    /// `performance`.
    #[serde(default)]
    pub per_frame: bool,
    /// Adds a table of source lines by self time; requires `performance`.
    #[serde(default)]
    pub line_profile: bool,
    /// Number of lines in the line table, by self time: default 15, 0 for all; requires `line_profile`.
    pub line_limit: Option<u32>,
    /// Lists each frame's interpreter work as a bar chart and values in ms; requires `performance`.
    #[serde(default)]
    pub frame_work: bool,
    /// Adds the terminal-extension commands the program printed: counts by kind and the first 12 decoded.
    #[serde(default)]
    pub commands: bool,
    /// Runs the program 2 to 10 times and reports each work figure as the median with its range; requires
    /// `performance`.
    pub repeat: Option<u8>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct TestRunRequest {
    /// The program: `code`, `path`, or `project` with `entry`.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// The cases, each a run of the program with its own `params` and input; 1 to 50 with those of `cases_path`.
    #[serde(default)]
    pub cases: Vec<TestCase>,
    /// A JSON file of cases, relative to the current folder: an array, or an object with `cases`; they run first.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub cases_path: Option<String>,
    /// Simulated-world seed text for every case; defaults to the project's `run.seed`, else `test`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub seed: Option<String>,
    /// Greybel features for cases without their own `features`; omit for all, `[]` for a vanilla Grey Hack terminal.
    pub features: Option<Vec<Feature>>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Execution timeout of each case in seconds, unless a case overrides it: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
    /// Terminal text of failing cases, at most their last 20 lines; default `auto`.
    #[serde(default)]
    pub terminal: TerminalDetail,
    /// Runs every case in Grey Hack single-player, one after another; needs `--allow-game`.
    #[serde(default)]
    pub in_game: bool,
    /// Also shows the terminal text of passing cases, as for failing ones, while writing cases.
    #[serde(default)]
    pub terminal_on_pass: bool,
    /// With `code` alone, also writes the current project's `build.assets` and `build.pack` upload files into the
    /// world.
    #[serde(default)]
    pub assets: bool,
    /// Terminal window width in pixels of every case without its own: default 1000, from 100 to 4000.
    pub window_width: Option<u16>,
    /// Terminal window height in pixels of every case without its own: default 600, from 100 to 4000.
    pub window_height: Option<u16>,
}

/// One of the `programs` of `run`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct GroupProgram {
    /// Name shown in the results; defaults to its number.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub name: Option<String>,
    /// The program: `code`, `path`, or `project` with `entry`.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Ordered program input lines.
    #[serde(default)]
    pub input: Vec<String>,
    /// Key presses for `poll_input` and any-key `user_input`.
    #[serde(default)]
    pub keys: Vec<KeyInput>,
    /// A player's actions in the program's script windows (`create_window`), each through the window's client rules.
    #[serde(default)]
    pub window_events: Vec<WindowEventEntry>,
    /// What `window_events` times count from; default `window`, the event's window appearing.
    #[serde(default)]
    pub window_events_from: WindowEventClock,
    /// Seconds to wait after the first program starts before starting this one: default 0.
    pub start_delay_seconds: Option<f64>,
}

impl TestRunRequest {
    const CASE_LIMIT: usize = 50;
}

impl RunRequest {
    const PROGRAM_LIMIT: usize = 8;

    fn is_debug(&self) -> bool {
        !self.breakpoints.is_empty() || !self.watch.is_empty() || self.max_stops.is_some()
    }

    fn verify_programs(&self) -> Result<(), RunError> {
        if !(2..=Self::PROGRAM_LIMIT).contains(&self.programs.len()) {
            return Err(RunError::ProgramCount);
        }

        if !self.source.is_empty() {
            return Err(RunError::ProgramsWithSource);
        }

        let program_fields = [
            ("params", self.params.is_some()),
            ("input", !self.input.is_empty()),
            ("keys", !self.keys.is_empty()),
            ("window_events", !self.window_events.is_empty()),
        ];
        let single_fields = [
            ("in_game", self.in_game),
            ("breakpoints", !self.breakpoints.is_empty()),
            ("watch", !self.watch.is_empty()),
            ("locals", self.locals.is_some()),
            ("max_stops", self.max_stops.is_some()),
            ("report` or `screenshot", self.inspection.has_request()),
            (
                "terminal",
                self.inspection.terminal.terminal != TerminalDetail::Auto,
            ),
            ("performance", self.performance),
            ("function_limit", self.function_limit.is_some()),
            ("per_frame", self.per_frame),
            ("line_profile", self.line_profile),
            ("line_limit", self.line_limit.is_some()),
            ("frame_work", self.frame_work),
            ("repeat", self.repeat.is_some()),
            ("frames", self.frames.is_some()),
        ];

        if let Some((field, _)) = program_fields.into_iter().find(|(_, has_value)| *has_value) {
            return Err(RunError::ProgramField { field });
        }

        if let Some((field, _)) = single_fields.into_iter().find(|(_, has_value)| *has_value) {
            return Err(RunError::SingleProgramField { field });
        }

        Ok(())
    }
}

#[tool_router(router = run_router, vis = "pub(in crate::server)")]
impl Server {
    #[tool(
        description = "Runs a GreyScript program in the simulated world, or in Grey Hack with `in_game`, and returns how it ended and its terminal; supports input, keys, window events, breakpoints, screenshots and profiling."
    )]
    async fn run(
        &self,
        Parameters(params): Parameters<RunRequest>,
    ) -> Result<CallToolResult, RunError> {
        if !params.programs.is_empty() {
            params.verify_programs()?;

            let (text, world) = self.run_group(params).await?;

            return Ok(CallToolResult::success(vec![
                ContentBlock::text(text),
                ContentBlock::text(world),
            ]));
        }

        let is_debug = params.is_debug();

        if let Some(count) = params.repeat
            && (!params.performance
                || is_debug
                || !(WorkSpread::MIN_RUN_COUNT..=WorkSpread::MAX_RUN_COUNT).contains(&count))
        {
            return Err(RunError::Repeat);
        }

        let is_implicit = params.source.is_implicit();
        let source = params.source.into_source()?;
        let entry_note = ProgramSelection::describe_implicit_entry(&source)
            .filter(|_| is_implicit)
            .map(|note| format!("\n{note}"))
            .unwrap_or_default();
        let include_assets = params.assets || source.has_project();
        let source = source.into_documents();
        let entry = source.0.clone();
        let mut project = RequestProject::open(&entry, params.profile.as_deref())?;
        let place = self.resolve_place(params.in_game)?;

        project.set_run(params.seed, params.params);
        project.set_features(params.features);
        project.select_assets(&source, include_assets);

        let timeout = Program::resolve_timeout(params.timeout_seconds);
        let keys = KeyInput::parse_key_presses(&params.keys, place, params.keys_from.clone())?;
        let program = Program::new(
            &project,
            source,
            place,
            params.variables,
            params.input,
            is_debug,
        )
        .with_keys(keys)
        .with_window_events(&params.window_events, &params.window_events_from)?;
        let frame_config = params
            .frames
            .as_ref()
            .map(|frames| frames.resolve_config(params.inspection.images))
            .transpose()?;
        let program = match (params.performance, params.line_profile) {
            (true, true) => program.with_function_profile().with_line_profile(),
            (true, false) => program.with_function_profile(),
            (false, _) => program,
        };
        let program = if params.performance || frame_config.is_some() {
            program.with_frame_log()
        } else {
            program
        };
        let split_rule = program.split_rule;
        let inspection = params.inspection.into_inspection();
        let (width, height) = inspection.pixel_size();
        let program = program.with_terminal_size(width, height);
        let program = if frame_config.is_some() {
            program.with_game_capture(width, height, true)
        } else {
            program
        };
        let world = program.format_world(&self.runtime);
        let environment = program
            .describe_variables()
            .map(|variables| format!("\n{variables}"))
            .unwrap_or_default();
        let repeats: Vec<Program> = (1..params.repeat.unwrap_or(1))
            .map(|_| program.clone())
            .collect();
        let (stops, outcome) = if is_debug {
            let breakpoints = BreakpointRequest::group_by_file(params.breakpoints, &entry)?;
            let (stops, outcome) = DebugRun::new(
                breakpoints,
                params.watch,
                params.max_stops,
                params.locals.unwrap_or(true),
            )
            .run(&program, &self.runtime, timeout)
            .await
            .map_err(|failure| RunError::Launch { failure })?;

            (format!("{stops}\n\n"), outcome)
        } else {
            (String::new(), program.run(&self.runtime, timeout).await)
        };
        let mut summary = outcome
            .format_summary(timeout)
            .map_err(|failure| RunError::Launch {
                failure: failure.clone(),
            })?;

        if matches!(outcome.exit, Ok(Exit::Crash { .. }))
            && let Some(note) = inspection.describe_failure_images()
        {
            let _ = write!(summary, "\n{note}");
        }

        let window_cover = outcome.describe_window_cover();
        let has_frame_report =
            outcome.frames.is_some() && (params.performance || frame_config.is_some());

        if !has_frame_report && let Some(note) = &window_cover {
            let _ = write!(summary, "\n{note}");
        }

        let (sections, image) = inspection.create_contents(
            &outcome.rich_lines,
            &outcome.region_layout,
            split_rule,
            outcome.excess_units,
            outcome.game_image.as_deref(),
        );
        let spread = if repeats.is_empty() {
            String::new()
        } else {
            let run_count = repeats.len() + 1;
            let mut estimates: Vec<GameEstimate> = outcome
                .frames
                .as_ref()
                .and_then(GameEstimate::new)
                .into_iter()
                .collect();

            for repeat in repeats {
                let outcome = repeat.run(&self.runtime, timeout).await;

                estimates.extend(outcome.frames.as_ref().and_then(GameEstimate::new));
            }

            WorkSpread::new(estimates, run_count, params.in_game).format()
        };
        let is_game_available = params.performance
            && !params.in_game
            && !params.line_profile
            && self.is_game_available().await;
        let performance = outcome
            .frames
            .as_ref()
            .filter(|_| params.performance)
            .map(|frames| {
                let functions = outcome
                    .function_profile
                    .as_ref()
                    .map(|table| {
                        let first_frame = frames.frames().first().map(|frame| frame.time);

                        format!(
                            "\n{}",
                            table.format(
                                params.function_limit,
                                params.per_frame,
                                first_frame,
                                Some(FrameWork::new(frames)),
                            )
                        )
                    })
                    .unwrap_or_default();
                let lines = match (&outcome.line_profile, params.line_profile) {
                    (Some(table), true) => format!(
                        "\nFrame times above include line profiling, which slows a run (about 2 to 3 times in the \
                         simulator, about 45–50% in the game together with function profiling); compare lines with \
                         each other and measure frame times without `line_profile`.\n{}",
                        table.format(params.line_limit)
                    ),
                    (None, true) => {
                        "\nLine times: none; an in-game line profile needs the current message hook.".to_owned()
                    }
                    (_, false) => String::new(),
                };

                let source = if frames.frames().iter().any(|frame| frame.image.is_some()) {
                    match frames.describe_image_coverage() {
                        Some(coverage) => format!("\nFrame images drawn by Grey Hack. {coverage}"),
                        None => "\nFrame images drawn by Grey Hack.".to_owned(),
                    }
                } else if let Some(Err(reason)) = outcome.game_image.as_deref() {
                    format!("\nFrame images drawn by the simulator: {reason}")
                } else {
                    String::new()
                };

                let speed = if params.in_game {
                    GameEstimate::new(frames)
                        .map(|estimate| estimate.format_game_work())
                        .unwrap_or_default()
                } else if params.line_profile {
                    "\nGrey Hack estimate omitted: line profiling slows the simulated run."
                        .to_owned()
                } else if is_game_available {
                    GameEstimate::new(frames).map_or_else(
                        GameEstimate::format_multipliers_brief,
                        |estimate| estimate.format_brief(),
                    )
                } else {
                    GameEstimate::new(frames)
                        .map_or_else(GameEstimate::format_multipliers, |estimate| {
                            estimate.format()
                        })
                };
                let work = if params.frame_work {
                    FrameWorkList::new(frames).format()
                } else {
                    String::new()
                };

                let metrics = [
                    outcome.game_frame_metrics.format(),
                    outcome.game_frame_metrics.format_captures(),
                ]
                .into_iter()
                .flatten()
                .fold(String::new(), |mut text, section| {
                    let _ = write!(text, "\n{section}");

                    text
                });
                let statistics = if params.in_game {
                    frames.format_game_frame_statistics()
                } else {
                    frames.format_statistics()
                };
                let shows = if params.in_game {
                    outcome
                        .game_frame_metrics
                        .format_shows(frames.next_number() - 1)
                        .map(|text| format!("\n{text}"))
                        .unwrap_or_default()
                } else {
                    String::new()
                };

                let overhead = if params.in_game {
                    GameEstimate::PROFILE_COST_NOTE
                } else {
                    ""
                };
                let cover = window_cover
                    .as_ref()
                    .map(|note| format!("\n{note}"))
                    .unwrap_or_default();

                format!(
                    "\n\nPerformance:\n{statistics}{overhead}{cover}{}{shows}{speed}{spread}{work}{source}{metrics}{functions}{lines}",
                    outcome.extension_use.format()
                )
            })
            .unwrap_or_default();

        let (frame_text, frame_images) = match (frame_config, &outcome.frames) {
            (Some(config), Some(frames)) => {
                let sheet = FrameSheet::new(
                    config,
                    split_rule,
                    inspection.width,
                    inspection.height,
                    inspection.image_transform,
                );
                let choice = sheet.select_from(
                    frames,
                    1,
                    FrameScreenshot::new(outcome.screenshot_frame, outcome.game_image.as_deref()),
                );
                let (mut text, images) = sheet
                    .create_contents(choice, inspection.images, outcome.window.as_ref())
                    .await;

                if frames.frames().iter().all(|frame| frame.image.is_none())
                    && let Some(Err(reason)) = outcome.game_image.as_deref()
                {
                    let _ = write!(text, "\nFrames drawn by the simulator: {reason}");
                }

                if !params.performance {
                    if let Some(coverage) = frames.describe_image_coverage() {
                        let _ = write!(text, "\n{coverage}");
                    }

                    if let Some(captures) = outcome.game_frame_metrics.format_captures() {
                        let _ = write!(text, "\n{captures}");
                    }

                    if let Some(note) = &window_cover {
                        let _ = write!(text, "\n{note}");
                    }
                }

                (text, images)
            }
            _ => (String::new(), Vec::new()),
        };
        let window_image = outcome
            .window
            .as_ref()
            .filter(|_| inspection.images == ImageDetail::Inline)
            .and_then(WindowReport::draw_last_window);
        let mut contents = vec![ContentBlock::text(format!(
            "{stops}{summary}{entry_note}{environment}{keys}{windows}{terminal}{sections}{performance}{commands}{frame_text}",
            windows = outcome
                .window
                .as_ref()
                .map(|report| format!("\n\n{}", report.text()))
                .unwrap_or_default(),
            commands = if params.commands {
                outcome.extension_use.command_log.format()
            } else {
                String::new()
            },
            keys = outcome
                .key_clock_failure
                .as_ref()
                .or(outcome.key_deliveries.as_ref())
                .filter(|_| !params.keys.is_empty())
                .map(|text| format!("\n{text}"))
                .unwrap_or_default(),
            terminal = inspection
                .terminal
                .select_text(&outcome.screen)
                .map(|screen| format!("\n\nTerminal:\n{screen}"))
                .unwrap_or_default()
        ))];

        contents.extend(image);
        contents
            .extend(window_image.map(|png| ContentBlock::image(STANDARD.encode(png), "image/png")));
        contents.extend(frame_images);
        contents.push(ContentBlock::text(world));

        Ok(CallToolResult::success(contents))
    }

    #[tool(
        description = "Tests a GreyScript program in the simulated world, or in Grey Hack with `in_game`: runs it once per case with the case's params, input and keys, and checks its terminal, script window and exit."
    )]
    async fn run_tests(
        &self,
        Parameters(params): Parameters<TestRunRequest>,
    ) -> Result<CallToolResult, RunError> {
        let mut cases =
            match params.cases_path.as_deref() {
                Some(path) => TestCase::read_file(path, self.tool_router.get("run_tests"))
                    .map_err(|message| RunError::CaseFile {
                        path: path.to_owned(),
                        message,
                    })?,
                None => Vec::new(),
            };

        cases.extend(params.cases);

        let terminal = params.terminal;
        let terminal_on_pass = params.terminal_on_pass;

        if cases.is_empty() || cases.len() > TestRunRequest::CASE_LIMIT {
            return Err(RunError::CaseCount);
        }

        let place = self.resolve_place(params.in_game)?;
        let mut include_assets = params.assets;
        let mut entry_note = None;
        let default_source = if cases.iter().all(|case| case.path.is_some()) {
            None
        } else {
            let is_implicit = params.source.is_implicit();
            let source = params.source.into_source()?;

            include_assets |= source.has_project();

            if is_implicit {
                entry_note = ProgramSelection::describe_implicit_entry(&source);
            }

            Some(source.into_documents())
        };
        let mut results = Vec::new();
        let mut world = String::new();
        let mut window_cover: Option<GameWindowCover> = None;

        for (index, case) in cases.iter().enumerate() {
            let timeout = Program::resolve_timeout(case.timeout_seconds.or(params.timeout_seconds));
            let source = match (&case.path, &default_source) {
                (Some(path), _) => SourceDocument::from_path(path)?.into_documents(),
                (None, Some(source)) => source.clone(),
                (None, None) => unreachable!("a case without a path has the request's program"),
            };
            let mut case_project = RequestProject::open(&source.0, params.profile.as_deref())?;

            case_project.set_run(params.seed.clone(), None);
            case_project.set_features(case.features.clone().or_else(|| params.features.clone()));

            case_project.set_run(None, case.params.clone());
            case_project.select_assets(&source, include_assets);

            let program = Program::new(
                &case_project,
                source.clone(),
                place,
                params.variables.clone(),
                case.input.clone(),
                false,
            )
            .with_keys(KeyInput::parse_key_presses(
                &case.keys,
                place,
                case.keys_from.clone(),
            )?)
            .with_window_events(&case.window_events, &case.window_events_from)?;

            if case.expected_events.is_some() && program.is_game() {
                return Err(RequestError::GameWindowEvents.into());
            }

            let window = case.select_window_size(params.window_width, params.window_height);
            let inspection = case.create_inspection(window);
            let (width, height) = (u32::from(window.0), u32::from(window.1));
            let program = program.with_terminal_size(width, height);

            if world.is_empty() {
                world = program.format_world(&self.runtime);
            }

            let split_rule = program.split_rule;
            let outcome = program.run(&self.runtime, timeout).await;
            let capture = inspection
                .map(|inspection| {
                    inspection
                        .create_contents(
                            &outcome.rich_lines,
                            &outcome.region_layout,
                            split_rule,
                            outcome.excess_units,
                            outcome.game_image.as_deref(),
                        )
                        .0
                })
                .unwrap_or_default();

            if let Some(cover) = &outcome.window_cover {
                window_cover = Some(window_cover.map_or(*cover, |total| total.add(cover)));
            }

            let window_capture = case.capture_window(&outcome);
            let capture = match (capture.is_empty(), window_capture.is_empty()) {
                (_, true) => capture,
                (true, false) => window_capture,
                (false, false) => format!("{capture}\n{window_capture}"),
            };

            results.push(case.check(index, &outcome, timeout).with_capture(capture));
        }

        let mut summary =
            TestCase::format_summary(&results, entry_note.as_deref(), terminal, terminal_on_pass);

        if let Some(note) = window_cover
            .as_ref()
            .and_then(GameWindowCover::describe_runs)
        {
            let _ = write!(summary, "\n\n{note}");
        }

        Ok(CallToolResult::success(vec![
            ContentBlock::text(summary),
            ContentBlock::text(world),
        ]))
    }
}

impl Server {
    async fn run_group(&self, params: RunRequest) -> Result<(String, String), RunError> {
        let mut group = ProgramGroup::default();

        for program in params.programs {
            let source = program.source.into_source()?.into_documents();
            let mut project = RequestProject::open(&source.0, params.profile.as_deref())?;

            project.set_run(params.seed.clone(), program.params);
            project.set_features(params.features.clone());
            group.add(
                program.name,
                Program::new(
                    &project,
                    source,
                    LaunchTarget::Simulation,
                    params.variables.clone(),
                    program.input,
                    false,
                )
                .with_keys(KeyInput::parse_key_presses(
                    &program.keys,
                    LaunchTarget::Simulation,
                    KeyClock::Start,
                )?)
                .with_window_events(&program.window_events, &program.window_events_from)?,
                program.start_delay_seconds,
            );
        }

        let timeout = Program::resolve_timeout(params.timeout_seconds);
        let world = group.format_world(&self.runtime);

        group
            .run(&self.runtime, timeout)
            .await
            .map(|text| (text, world))
            .map_err(|failure| RunError::Launch { failure })
    }
}
