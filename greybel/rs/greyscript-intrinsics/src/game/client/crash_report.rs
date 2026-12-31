use greybel_interpreter::{Location, RuntimeError, RuntimeErrorKind};
use greybel_source_map::SourceMap;

use crate::error::IntrinsicError;

/// `GreyInterpreter.errorOutput` prints `MiniscriptException.Description`, Greybel's hook prints the call stack
/// (`Interpreter.ReportError`), and `GreyInterpreter.RunUntilDone` prints the memory-limit line.
pub(crate) struct CrashReport<'a> {
    pub(crate) error: &'a RuntimeError,
    pub(crate) source_map: &'a SourceMap,
    /// `error.stack` ends with this many launcher frames.
    pub(crate) launcher_frame_count: usize,
}

impl CrashReport<'_> {
    /// `GreyInterpreter.RunUntilDone` shows a game crash as a message outside the terminal.
    pub(crate) fn create_lines(&self) -> Vec<String> {
        let error = self.error;

        if self.is_game_crash() {
            return Vec::new();
        }

        if error.kind == RuntimeErrorKind::MemoryLimit {
            return vec![format!("<b>{error}</b>")];
        }

        let frames = &error.stack[..error.stack.len().saturating_sub(self.launcher_frame_count)];
        let location = frames
            .first()
            .map(|at| match self.locate(at) {
                ("", line) => format!(" [line {line}]"),
                (source, line) => format!(" [{source} line {line}]"),
            })
            .unwrap_or_default();
        // `TAC.Machine.GetStack` lists the frames innermost first.
        let call_stack = frames.iter().map(|at| {
            let (source, line) = self.locate(at);

            format!("<color=red>  {source}:{line}</color>")
        });

        std::iter::once(format!(
            "<color=red>Runtime Error: {error}{location}</color>"
        ))
        .chain(call_stack)
        .collect()
    }

    fn locate<'a>(&'a self, at: &'a Location) -> (&'a str, u32) {
        self.source_map
            .locate(at.line)
            .map_or((&at.path, at.line), |location| {
                (location.source, location.line)
            })
    }

    fn is_game_crash(&self) -> bool {
        self.error.kind == RuntimeErrorKind::GameCrash
            || matches!(
                self.error.native::<IntrinsicError>(),
                Some(IntrinsicError::GameCrash)
            )
    }
}
