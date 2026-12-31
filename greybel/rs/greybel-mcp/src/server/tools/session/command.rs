use std::time::Duration;

use greybel_io::Key;
use greybel_runtime::protocol::StepMode;
use greyhack_script_window::WindowEvent;
use rmcp::model::{CallToolResult, ContentBlock};

use crate::server::program::{FrameSheetConfig, TerminalInspection};
use crate::server::request::{BreakpointRequest, TerminalDetail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionKind {
    Run,
    Debug,
    Repl,
}

impl SessionKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Debug => "debug",
            Self::Repl => "repl",
        }
    }

    pub const fn lists_locals(self) -> bool {
        !matches!(self, Self::Run)
    }
}

pub enum SessionCommand {
    Status {
        until_output: Option<String>,
    },
    Report {
        terminal: TerminalDetail,
    },
    Input {
        line: Option<String>,
        key: Option<Key>,
    },
    Pause,
    Continue,
    Step {
        mode: StepMode,
    },
    Evaluate {
        code: String,
        input: Vec<String>,
        timeout: Duration,
    },
    Breakpoints {
        requests: Vec<BreakpointRequest>,
    },
    Screen {
        inspection: Box<TerminalInspection>,
        frame_config: Option<FrameSheetConfig>,
    },
    WindowEvent {
        event: WindowEvent,
    },
    Window,
    End {
        terminal: TerminalDetail,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionPhase {
    Execution,
    InputRequest,
    Stop,
    Exit,
}

pub struct SessionReply {
    pub contents: Vec<ContentBlock>,
    pub is_error: bool,
    pub is_final: bool,
    pub phase: SessionPhase,
    pub summary: String,
    pub has_output_match: bool,
}

impl SessionReply {
    pub fn combine(replies: Vec<Self>) -> CallToolResult {
        if replies.len() == 1 {
            return replies
                .into_iter()
                .next()
                .map_or_else(|| CallToolResult::success(Vec::new()), Self::into_result);
        }

        let texts: Vec<String> = replies
            .iter()
            .flat_map(|reply| &reply.contents)
            .filter_map(|content| content.as_text().map(|text| text.text.clone()))
            .collect();

        CallToolResult::success(vec![ContentBlock::text(texts.join("\n\n"))])
    }

    pub fn into_result(self) -> CallToolResult {
        if self.is_error {
            CallToolResult::error(self.contents)
        } else {
            CallToolResult::success(self.contents)
        }
    }
}
