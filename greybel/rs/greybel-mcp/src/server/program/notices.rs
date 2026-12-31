use greybel_runtime::protocol::{BreakpointReport, BreakpointResolution, GameWindowCover};

use super::{FunctionProfileTable, LineProfileTable};
use crate::server::request::HookVersionWarning;

#[derive(Default)]
pub struct NoticeContainer {
    pub hook_version_warning: Option<HookVersionWarning>,
    pub function_profile: Option<FunctionProfileTable>,
    pub line_profile: Option<LineProfileTable>,
    pub breakpoint_resolutions: Vec<BreakpointResolution<'static>>,
    pub breakpoint_reports: Vec<BreakpointReport<'static>>,
    pub window_cover: Option<GameWindowCover>,
    pub messages: Vec<String>,
    pub pack_notes: Vec<String>,
    pub line_messages: Vec<(String, u32, String)>,
}
