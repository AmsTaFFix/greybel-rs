use std::sync::Arc;

use crate::censor::Censor;
use crate::error::ApplyError;
use crate::model::{CloseCause, GuiEvent, GuiOp, GuiOpType, ScriptWindow};
use crate::style::Appearance;

/// The terminal's side of script windows (`Terminal.scriptWindow` and `ApplyGuiOps`): at most one open window, the
/// windows that closed, and the events the page sends to the program.
#[derive(Debug, Clone)]
pub struct WindowHost {
    appearance: Arc<Appearance>,
    censor: Censor,
    window: Option<ScriptWindow>,
    former: Vec<ScriptWindow>,
    outbox: Vec<GuiEvent>,
    time: u64,
    is_editor_native: bool,
}

impl WindowHost {
    #[must_use]
    pub fn new(appearance: Arc<Appearance>, censor: Censor) -> Self {
        Self {
            appearance,
            censor,
            window: None,
            former: Vec::new(),
            outbox: Vec::new(),
            time: 0,
            is_editor_native: false,
        }
    }

    /// The page edits the edited field in a native text field over the window, which draws its text, caret and
    /// selection: the display list omits them.
    pub fn set_editor_native(&mut self, is_native: bool) {
        self.is_editor_native = is_native;

        if let Some(window) = &mut self.window {
            window.is_editor_native = is_native;
        }
    }

    #[must_use]
    pub fn window(&self) -> Option<&ScriptWindow> {
        self.window.as_ref()
    }

    pub fn window_mut(&mut self) -> Option<&mut ScriptWindow> {
        self.window.as_mut()
    }

    /// The windows that closed, oldest first.
    #[must_use]
    pub fn former_windows(&self) -> &[ScriptWindow] {
        &self.former
    }

    /// Every window the host had, oldest first, the open one last.
    pub fn history(&self) -> impl Iterator<Item = &ScriptWindow> {
        self.former.iter().chain(&self.window)
    }

    #[must_use]
    pub const fn censor(&self) -> Censor {
        self.censor
    }

    #[must_use]
    pub const fn time(&self) -> u64 {
        self.time
    }

    /// `Terminal.ApplyGuiOps`: a `CreateWindow` replaces the window; other ops apply to the window with their id and are
    /// ignored otherwise. An op the game's client would throw on stops the list there.
    pub fn apply(&mut self, ops: &[GuiOp], time: u64) -> Result<(), ApplyError> {
        self.time = self.time.max(time);

        for op in ops {
            if op.op == GuiOpType::CreateWindow {
                self.retire(CloseCause::Replacement);

                let mut window =
                    ScriptWindow::create(Arc::clone(&self.appearance), self.censor, op, self.time);

                window.is_editor_native = self.is_editor_native;
                self.window = Some(window);
                continue;
            }

            let Some(window) = self
                .window
                .as_mut()
                .filter(|window| window.window == op.window)
            else {
                continue;
            };

            if op.op == GuiOpType::CloseWindow {
                self.retire(CloseCause::Program);
                continue;
            }

            window.apply(op, self.time)?;
        }

        Ok(())
    }

    /// The IO protocol's `ApplyGuiOps`: its censor applies to these ops and later ones.
    pub fn apply_protocol(
        &mut self,
        ops: &[greybel_io::GuiOp],
        censor: Option<&[greybel_io::CensorMode]>,
        time: u64,
    ) -> Result<(), ApplyError> {
        self.set_censor(Censor::from_protocol(censor));

        let ops: Vec<GuiOp> = ops.iter().map(GuiOp::from_protocol).collect();

        self.apply(&ops, time)
    }

    /// The streaming modes for the texts and items the ops set from now on.
    pub fn set_censor(&mut self, censor: Censor) {
        self.censor = censor;
        if let Some(window) = &mut self.window {
            window.censor = censor;
        }
    }

    /// One frame: the window's `Update`, then the events it sent since the previous frame, oldest first.
    pub fn update(&mut self, time: u64) -> Vec<GuiEvent> {
        self.time = self.time.max(time);
        if let Some(window) = &mut self.window {
            window.update(self.time);
            self.outbox.extend(window.take_outbox());
        }

        std::mem::take(&mut self.outbox)
    }

    /// Moves the page's clock to `time` between frames, for a player's action at that time.
    pub fn advance(&mut self, time: u64) {
        self.time = self.time.max(time);

        if let Some(window) = &mut self.window {
            window.time = self.time;
        }
    }

    #[must_use]
    pub fn next_event_time(&self) -> Option<u64> {
        self.window.as_ref()?.events().next_due()
    }

    /// The player's close button: `close` goes out at once.
    pub fn close_by_player(&mut self) {
        if let Some(window) = &mut self.window {
            window.close_by_player(self.time);
            self.outbox.extend(window.take_outbox());
        }

        if let Some(window) = self.window.take() {
            self.former.push(window);
        }
    }

    /// The terminal closed (`Terminal.CloseWindow`): the window goes without an event.
    pub fn close_by_page(&mut self) {
        self.retire(CloseCause::Page);
    }

    pub(crate) fn flush_window(&mut self) {
        let Some(window) = &mut self.window else {
            return;
        };

        self.outbox.extend(window.take_outbox());

        if window.closure.is_some()
            && let Some(window) = self.window.take()
        {
            self.former.push(window);
        }
    }

    fn retire(&mut self, cause: CloseCause) {
        if let Some(mut window) = self.window.take() {
            window.closure = Some((self.time, cause));
            window.popup = None;
            window.edit = None;
            self.former.push(window);
        }
    }
}
