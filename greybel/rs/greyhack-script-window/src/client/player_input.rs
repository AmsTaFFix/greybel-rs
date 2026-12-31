use crate::client::{Key, WindowAction};
use crate::error::Refusal;
use crate::host::WindowHost;
use crate::model::{GuiEventType, GuiWidgetType};

impl WindowHost {
    pub fn key_down(&mut self, key: Key, is_shift: bool) {
        if let Some(window) = self.window_mut() {
            window.key_down(key, is_shift);
        }

        self.flush_window();
    }

    pub fn type_text(&mut self, text: &str) {
        if let Some(window) = self.window_mut() {
            window.type_text(text);
        }
    }

    pub fn pointer_move(&mut self, point: [f32; 2]) {
        if let Some(window) = self.window_mut() {
            window.hover = Some(window.hit_test(point));
        }
    }

    pub fn pointer_exit(&mut self) {
        if let Some(window) = self.window_mut() {
            window.hover = None;
        }
    }

    pub fn pointer_down(&mut self, point: [f32; 2]) {
        if let Some(window) = self.window_mut() {
            window.pointer_down(point);
        }
    }

    pub fn pointer_up(&mut self, point: [f32; 2]) {
        let is_close = self
            .window_mut()
            .is_some_and(|window| window.pointer_up(point));

        if is_close {
            self.close_by_player();
        }

        self.flush_window();
    }

    /// A wheel turn of `notches` (positive scrolls down) over `point`.
    pub fn wheel(&mut self, point: [f32; 2], notches: f32) {
        if let Some(window) = self.window_mut() {
            window.wheel(point, notches);
        }
    }

    pub fn set_focus(&mut self, has_focus: bool) {
        if let Some(window) = self.window_mut() {
            window.set_focus(has_focus);
        }
    }

    /// Sets an input field's text as the page's editor typed it, without an event.
    pub fn set_input_text(&mut self, id: &str, text: &str) -> Result<(), Refusal> {
        let window = self.window_mut().ok_or(Refusal::NoWindow)?;
        let node = window.require_usable(id)?;

        if !window.nodes[node].kind.has_input() {
            return Err(window.wrong_kind(node, "take text"));
        }

        window.replace_text(node, text);

        Ok(())
    }

    pub fn perform(&mut self, action: &WindowAction) -> Result<(), Refusal> {
        let window = self.window_mut().ok_or(Refusal::NoWindow)?;

        if !window.is_visible {
            return Err(Refusal::WindowInvisible);
        }

        match action {
            WindowAction::Close => {
                self.close_by_player();

                return Ok(());
            }
            WindowAction::Set { values } => {
                for (id, value) in values {
                    let node = window.require_usable(id)?;

                    if !window.nodes[node].kind.has_input() {
                        return Err(window.wrong_kind(node, "take text"));
                    }

                    window.replace_text(node, value);
                }
            }
            WindowAction::Click { id } => {
                let node = window.require_usable(id)?;

                if window.nodes[node].kind != GuiWidgetType::Button {
                    return Err(window.wrong_kind(node, "be clicked"));
                }

                window.raise(node, GuiEventType::Click);
            }
            WindowAction::Change { id, value } => {
                let node = window.require_usable(id)?;

                window.change(node, value.as_deref())?;
            }
            WindowAction::Submit { id, value } => {
                let node = window.require_usable(id)?;

                let kind = window.nodes[node].kind;

                if !kind.has_input() || !window.appearance.setup().input_field(kind).has_submit {
                    return Err(window.wrong_kind(node, "submit"));
                }

                if let Some(value) = value {
                    window.replace_text(node, value);
                }

                window.raise(node, GuiEventType::Submit);
            }
        }

        self.flush_window();

        Ok(())
    }
}
