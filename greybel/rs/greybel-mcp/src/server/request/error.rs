use std::path::PathBuf;

use greybel_documents::DocumentError;
use greybel_project::ProjectError;
use greyhack_script_window::ScheduleError;

#[derive(Debug, thiserror::Error)]
pub(crate) enum RequestError {
    #[error(
        "Provide `code` (GreyScript source), `path` (a file) or `project` (a folder with greybel.json); `code` may be \
         combined with `project`, but {names} were given."
    )]
    SeveralSources { names: String },
    #[error(
        "Provide `code` (GreyScript source), `path` (a file) or `project` (a folder with greybel.json); none was given \
         and the current folder has no greybel.json."
    )]
    NoSource,
    #[error("`entry` selects an entry of a `project`; give `project` too or use `path`.")]
    EntryWithoutProject,
    #[error("There is no greybel.json at {}.", path.display())]
    MissingManifest { path: PathBuf },
    #[error("{location} lists no `entries`; give the program with `path`.")]
    NoEntries { location: String },
    #[error("{location} has several `entries`; choose one with `entry`: {}.", entries.join(", "))]
    EntryChoice {
        location: String,
        entries: Vec<String>,
    },
    #[error("{location} has no entry `{entry}`; its `entries` are {}.", entries.join(", "))]
    UnknownEntry {
        location: String,
        entry: String,
        entries: Vec<String>,
    },
    #[error("This tool takes a file: give `path` or `project` instead of `code`.")]
    FileRequirement,
    #[error(
        "`frames` takes one of `count`, `every_seconds` (above 0), or `at_seconds` (nonnegative finite seconds)."
    )]
    FrameSelection,
    #[error(
        "`frames.from_seconds` and `frames.to_seconds` take nonnegative finite seconds, with `from_seconds` not after \
         `to_seconds`."
    )]
    FrameWindow,
    #[error("There is no file at {}.", path.display())]
    MissingFile { path: PathBuf },
    #[error("There is no file at `{start}`. Source code goes in `code`; `path` names a file.")]
    MissingSourceFile { start: String },
    #[error("{0}")]
    Project(#[from] ProjectError),
    #[error("{0}")]
    Document(#[from] DocumentError),
    #[error(
        "This server doesn't run programs in the game; that needs a server started with `greybel mcp --allow-game`."
    )]
    GameAccess,
    #[error("Unknown key name \"{0}\"; see the description of `keys`.")]
    UnknownKey(String),
    #[error(
        "Key \"{key}\" repeats with `repeat_seconds` and `until_seconds` together: `repeat_seconds` from 0.01, \
         `until_seconds` at or after `at_seconds`, and at most {limit} presses."
    )]
    KeyRepeat { key: String, limit: usize },
    #[error(
        "Key \"{key}\" uses `at_poll` from 1 with `polls` from 1, without `at_seconds`, `duration_seconds`, \
         `repeat_seconds` or `until_seconds`."
    )]
    KeyPoll { key: String },
    #[error(
        "Key \"{key}\" uses `at_poll`, which only simulated runs count; give an in-game run `at_seconds` instead."
    )]
    GameKeyPoll { key: String },
    #[error("In `window_events`, {0}.")]
    WindowSchedule(#[from] ScheduleError),
    #[error(
        "`at_wait` counts the program's reads of its window events, which only simulated runs report; give an in-game \
         run's window events `at_seconds` with `window_events_from` instead."
    )]
    GameWindowRead,
    #[error(
        "`expected_events` lists the events the program took, which only simulated runs report; check an in-game \
         case's terminal or `expected_window` instead."
    )]
    GameWindowEvents,
    #[error(
        "`images: \"saved\"` returns no frame images, so `frames` needs `folder` or `sheet_path` to save them to, or `changes: true` for only the change figures."
    )]
    FrameFileRequirement,
}

macro_rules! into_tool_contents {
    ($error:ty) => {
        impl rmcp::model::IntoContents for $error {
            fn into_contents(self) -> Vec<rmcp::model::ContentBlock> {
                rmcp::model::IntoContents::into_contents(self.to_string())
            }
        }
    };
}

pub(crate) use into_tool_contents;
