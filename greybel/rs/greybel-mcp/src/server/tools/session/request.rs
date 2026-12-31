use std::collections::BTreeMap;
use std::time::Duration;

use greyhack_script_window::{WindowEventClock, WindowEventEntry};
use schemars::JsonSchema;
use serde::Deserialize;

use super::command::SessionKind;
use super::{SessionError, SessionId};
use crate::server::program::{Program, WatchOptions};
use crate::server::request::{
    BreakpointRequest, Feature, FramesRequest, InspectionRequest, KeyClock, KeyInput, OptionalText,
    ProgramSelection, TerminalRequest,
};

/// How a session runs its program.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SessionKindRequest {
    /// Runs the program; it can be paused and resumed.
    #[default]
    Run,
    /// Stops at breakpoints and `debugger` statements; can step.
    Debug,
    /// Runs the code to its end; session_evaluate then runs more.
    Repl,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionStartRequest {
    /// How the session runs its program; default `run`.
    #[serde(default)]
    pub kind: SessionKindRequest,
    /// The program: `code`, `path`, or `project` with `entry`. A `repl` session may have none.
    #[serde(flatten)]
    pub source: ProgramSelection,
    /// With `project` and no `entry`: starts one session for each of the project's `entries`, in one group.
    #[serde(default)]
    pub all_entries: bool,
    /// Name of a group of sessions to coordinate; with `all_entries`, defaults to the project folder's name.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub group: Option<String>,
    /// Runs in Grey Hack single-player instead of the simulator; needs `--allow-game`.
    #[serde(default)]
    pub in_game: bool,
    /// Requests the program's input from the user through the client's elicitation instead of returning the prompt.
    #[serde(default)]
    pub prompt_user: bool,
    /// Program `params`; defaults to the project values.
    pub params: Option<Vec<String>>,
    /// Greybel features the session enables; omit for all, `[]` for a vanilla Grey Hack terminal.
    pub features: Option<Vec<Feature>>,
    /// Input lines read before the session waits for more.
    #[serde(default)]
    pub input: Vec<String>,
    /// Timed key presses for `poll_input` and any-key `user_input`, as for `run`.
    #[serde(default)]
    pub keys: Vec<KeyInput>,
    /// What `keys` times count from; default `start`.
    #[serde(default)]
    pub keys_from: KeyClock,
    /// A player's timed actions in the program's script windows, as for `run`.
    #[serde(default)]
    pub window_events: Vec<WindowEventEntry>,
    /// What `window_events` times count from, as for `run`.
    #[serde(default)]
    pub window_events_from: WindowEventClock,
    /// Where a `debug` session stops, besides `debugger` statements; `path` defaults to the session's program.
    #[serde(default)]
    pub breakpoints: Vec<BreakpointRequest>,
    /// Expressions evaluated at every stop of a `debug` session, such as `count + 1`.
    #[serde(default)]
    pub watch: Vec<String>,
    /// Lists the local variables at stops: default true for `debug` sessions, false for `run` sessions.
    pub locals: Option<bool>,
    /// Simulated-world seed text; defaults to the project's `run.seed`, else `test`. Sessions of one seed share its
    /// world.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub seed: Option<String>,
    /// Named `#envar` values that override project values.
    #[serde(default)]
    pub variables: BTreeMap<String, String>,
    /// Project `greybel.json` profile for build and run settings; defaults to base settings.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub profile: Option<String>,
    /// Seconds to let the program run before replying, unless it stops, waits for input or ends first: default 3,
    /// maximum 120.
    pub wait_seconds: Option<f64>,
    #[serde(flatten)]
    pub terminal: TerminalRequest,
    /// Streams the terminal live over HTTP on 127.0.0.1 until the session ends; the reply gives the address.
    #[serde(default)]
    pub stream: bool,
    /// Port of the stream; a free one when absent. Only for one session, not `all_entries`.
    pub stream_port: Option<u16>,
}

impl SessionStartRequest {
    pub fn resolve_watch(&self, kind: SessionKind) -> WatchOptions {
        WatchOptions::new(
            self.watch.clone(),
            self.locals.unwrap_or(kind.lists_locals()),
        )
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionInputRequest {
    /// Session id from session_start.
    #[serde(deserialize_with = "SessionId::deserialize")]
    pub session: u32,
    /// A line for a waiting `user_input`, or for the next one; an empty string presses Enter alone.
    pub line: Option<String>,
    /// A key press for a waiting any-key `user_input` or the next `poll_input`, named as in `keys`, such as `w` or
    /// `Enter`.
    #[serde(default, deserialize_with = "KeyInput::deserialize_optional")]
    pub key: Option<String>,
    /// Seconds to let the program run afterwards before replying: default 3, maximum 120.
    pub wait_seconds: Option<f64>,
    #[serde(flatten)]
    pub terminal: TerminalRequest,
}

/// Sessions a request is for: one `session`, or every session of a `group`.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionSelection {
    /// Session id from session_start.
    #[serde(default, deserialize_with = "SessionId::deserialize_optional")]
    pub session: Option<u32>,
    /// Group name from session_start, for all of its sessions.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub group: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionWaitRequest {
    /// The sessions to wait for: `session` or `group`.
    #[serde(flatten)]
    pub selection: SessionSelection,
    /// Waits until a session prints this text or ends, instead of until one stops or waits for input.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub until_output: Option<String>,
    /// Seconds to wait at most: default 3, maximum 120.
    pub wait_seconds: Option<f64>,
    #[serde(flatten)]
    pub terminal: TerminalRequest,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionSelectionRequest {
    /// The sessions: `session` or `group`.
    #[serde(flatten)]
    pub selection: SessionSelection,
    /// Seconds to let the programs run afterwards before replying: default 3, maximum 120.
    pub wait_seconds: Option<f64>,
    #[serde(flatten)]
    pub terminal: TerminalRequest,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionWaitSecondsRequest {
    /// Session id from session_start.
    #[serde(deserialize_with = "SessionId::deserialize")]
    pub session: u32,
    /// Seconds to let the program run before replying, unless it stops, waits for input or ends first: default 3,
    /// maximum 120.
    pub wait_seconds: Option<f64>,
    #[serde(flatten)]
    pub terminal: TerminalRequest,
}

/// How far a step goes.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum StepRequest {
    /// To the next statement of this function or its caller.
    Over,
    /// Into the function the statement calls.
    Into,
    /// Out to the caller.
    Out,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionStepRequest {
    /// Session id from session_start.
    #[serde(deserialize_with = "SessionId::deserialize")]
    pub session: u32,
    /// How far to step; default `over`.
    pub step: Option<StepRequest>,
    /// Seconds to let the program run before replying: default 3, maximum 120.
    pub wait_seconds: Option<f64>,
    #[serde(flatten)]
    pub terminal: TerminalRequest,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionEvaluateRequest {
    /// Session id from session_start.
    #[serde(deserialize_with = "SessionId::deserialize")]
    pub session: u32,
    /// GreyScript statements or an expression, run where the program is stopped; a final expression's value is
    /// returned. Variables and functions persist.
    pub code: String,
    /// Input lines for `user_input` calls of this code.
    #[serde(default)]
    pub input: Vec<String>,
    /// Seconds the code may run before the session is ended: default 10, maximum 120.
    pub timeout_seconds: Option<f64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionBreakpointsRequest {
    /// Session id from session_start.
    #[serde(deserialize_with = "SessionId::deserialize")]
    pub session: u32,
    /// The session's breakpoints, replacing the previous ones; empty removes them all.
    #[serde(default)]
    pub breakpoints: Vec<BreakpointRequest>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionScreenRequest {
    /// Session id from session_start.
    #[serde(deserialize_with = "SessionId::deserialize")]
    pub session: u32,
    /// A report or screenshot of the terminal as it is now.
    #[serde(flatten)]
    pub inspection: InspectionRequest,
    /// Adds images of the frames since the previous session_screen with `frames` (or since the start): a contact
    /// sheet, or `separate` images.
    pub frames: Option<FramesRequest>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionWindowEventRequest {
    /// Session id from session_start.
    #[serde(deserialize_with = "SessionId::deserialize")]
    pub session: u32,
    /// The player's action now, as one of `run`'s `window_events` without `at_seconds`, `at_wait` and `window`.
    pub event: WindowEventEntry,
    /// Seconds to let the program run afterwards before replying: default 3, maximum 120.
    pub wait_seconds: Option<f64>,
    #[serde(flatten)]
    pub terminal: TerminalRequest,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionWindowRequest {
    /// Session id from session_start.
    #[serde(deserialize_with = "SessionId::deserialize")]
    pub session: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionEndRequest {
    /// The sessions to end: `session` or `group`.
    #[serde(flatten)]
    pub selection: SessionSelection,
    #[serde(flatten)]
    pub terminal: TerminalRequest,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SessionListRequest {
    /// Lists only the sessions of this group.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub group: Option<String>,
}

pub struct SessionWait;

impl SessionWait {
    const DEFAULT: Duration = Duration::from_secs(3);

    pub fn resolve_duration(seconds: Option<f64>) -> Duration {
        seconds
            .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
            .map_or(Self::DEFAULT, Duration::from_secs_f64)
            .min(Program::MAX_TIMEOUT)
    }
}

impl SessionSelection {
    pub fn resolve_ids(
        &self,
        members: impl FnOnce(&str) -> Vec<u32>,
    ) -> Result<Vec<u32>, SessionError> {
        match (self.session, &self.group) {
            (Some(id), None) => Ok(vec![id]),
            (None, Some(group)) => {
                let ids = members(group);

                if ids.is_empty() {
                    Err(SessionError::Session(format!(
                        "The group `{group}` has no sessions; session_list shows the sessions."
                    )))
                } else {
                    Ok(ids)
                }
            }
            _ => Err(SessionError::Session(
                "Provide exactly one of `session` and `group`.".to_owned(),
            )),
        }
    }
}
