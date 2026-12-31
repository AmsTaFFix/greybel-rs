use std::cell::RefCell;
use std::rc::Rc;

use greybel_runtime::protocol::{
    BreakpointReport, BreakpointResolution, GameWindowCover, HookVersionNotice, LogMessage,
    ProfileReport, StopNotice,
};
use greybel_runtime_client::RuntimeReport;
use tokio::sync::mpsc::UnboundedSender;

use super::input::ProgramInput;
use super::notices::NoticeContainer;
use super::pack_notes::PackNoteLog;
use super::screen::ScreenCapture;
use super::{FunctionProfileTable, LineProfileTable, WindowPage};
use crate::server::request::HookVersionWarning;

pub struct ProgramReport {
    pub(super) input: Rc<ProgramInput>,
    pub(super) screen: Rc<RefCell<ScreenCapture>>,
    pub(super) stops: UnboundedSender<StopNotice>,
    pub(super) notices: Rc<RefCell<NoticeContainer>>,
    pub(super) pack_notes: Rc<PackNoteLog>,
    pub(super) window: Rc<WindowPage>,
}

impl RuntimeReport for ProgramReport {
    fn stop(&self, notice: StopNotice) {
        let _ = self.stops.send(notice);
    }

    fn log(&self, message: &LogMessage<'_>) {
        let mut notices = self.notices.borrow_mut();

        if let Some(module) = &message.pack_module {
            if self.pack_notes.insert(module) {
                notices.pack_notes.push(message.text.to_string());
            }

            return;
        }

        match &message.location {
            Some(location) => notices.line_messages.push((
                location.uri.clone(),
                location.line,
                message.text.to_string(),
            )),
            None => notices.messages.push(message.text.to_string()),
        }
    }

    fn report_hook_version(&self, notice: &HookVersionNotice<'_>) {
        self.notices.borrow_mut().hook_version_warning = Some(HookVersionWarning {
            version: notice.version.to_string(),
            target_version: notice.target_version.to_string(),
        });
    }

    fn report_profile(&self, report: &ProfileReport<'_>) {
        let mut notices = self.notices.borrow_mut();

        notices.function_profile = Some(FunctionProfileTable::new(report));
        notices.line_profile = LineProfileTable::new(report);
    }

    fn report_breakpoint_resolution(&self, resolution: BreakpointResolution<'static>) {
        self.notices
            .borrow_mut()
            .breakpoint_resolutions
            .push(resolution);
    }

    fn report_breakpoints(&self, report: BreakpointReport<'static>) {
        self.notices.borrow_mut().breakpoint_reports.push(report);
    }

    fn report_game_window_cover(&self, cover: &GameWindowCover) {
        self.notices.borrow_mut().window_cover = Some(*cover);
    }

    fn report_program_start(&self) {
        self.input.report_program_start();
        self.window.start();
        self.screen.borrow_mut().frames.start_clock();
    }
}
