use std::cell::{Cell, RefCell};
use std::rc::Rc;

use greybel_documents::{PathResolution, Uri};
use greybel_interpreter::{DebugControl, StopLineIndex};
use greybel_io::TerminalExtension;

use super::host::Host;
use super::yielder::Yielder;
use crate::breakpoints::BreakpointTable;
use crate::protocol::{BreakpointResolution, Launch, StopReason};
use crate::uri::EditorUri as _;

pub(crate) struct RuntimeState<H: Host> {
    pub host: H,
    pub control: Rc<DebugControl>,
    pub breakpoints: RefCell<BreakpointTable>,
    pub stop_reason: Cell<Option<StopReason>>,
    pub yielder: RefCell<Option<Yielder>>,
    pub game_image: RefCell<Option<Result<Vec<u8>, String>>>,
    pub terminal: RefCell<Option<Rc<TerminalExtension>>>,
}

impl<H: Host> RuntimeState<H> {
    pub(crate) fn attach_breakpoints(&self, stop_lines: StopLineIndex) {
        let resolutions = self.breakpoints.borrow_mut().attach(stop_lines);

        for (uri, breakpoints) in resolutions {
            self.control
                .set_breakpoints(&uri, self.breakpoints.borrow().lines(&uri));
            self.host
                .report_breakpoint_resolution(&BreakpointResolution {
                    uri: uri.into(),
                    breakpoints: breakpoints.into(),
                });
        }
    }

    pub(crate) fn report_breakpoints(&self) {
        for report in self.breakpoints.borrow().report() {
            self.host.report_breakpoints(&report);
        }
    }

    pub(crate) fn detach_breakpoints(&self) {
        let mut table = self.breakpoints.borrow_mut();

        table.detach();

        for uri in table.uris() {
            self.control.set_breakpoints(&uri, table.lines(&uri));
        }
    }

    pub(super) fn new(host: H) -> Self {
        Self {
            host,
            control: DebugControl::new(),
            breakpoints: RefCell::default(),
            stop_reason: Cell::new(None),
            yielder: RefCell::new(None),
            game_image: RefCell::new(None),
            terminal: RefCell::new(None),
        }
    }

    pub(crate) fn provider(&self, launch: &Launch<'_>) -> H::Provider {
        let parse = |uri: &str| Uri::parse(&uri.to_canonical()).ok();
        let resolution = launch.resolution();
        let resolution = match parse(&launch.entry) {
            Some(entry) => {
                resolution.with_base_folder(launch.root.as_deref().and_then(parse), &entry)
            }
            None => resolution,
        };

        self.host.provider(resolution)
    }
}

impl Launch<'_> {
    pub(crate) fn resolution(&self) -> PathResolution {
        PathResolution::new(self.extensions.iter().map(ToString::to_string))
    }
}
