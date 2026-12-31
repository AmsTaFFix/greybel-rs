use crate::client::Key;
use crate::model::{GuiEventType, GuiWidgetType, NodeId, ScriptWindow, Selection};
use crate::style::LineType;

impl ScriptWindow {
    pub(crate) fn key_down(&mut self, key: Key, is_shift: bool) {
        if !self.is_visible {
            return;
        }

        if let Some(dropdown) = self.popup {
            self.popup_key(dropdown, key);

            return;
        }

        if let Some(edit) = &self.edit {
            let node = edit.node;

            if key != Key::Tab {
                self.edit_key(node, key, is_shift);

                return;
            }
        }

        match key {
            Key::Tab => self.tab(is_shift),
            Key::Left | Key::Right => {
                if let Some(Selection::Widget(node)) = self.selection
                    && self.is_navigation_enabled
                    && let Some(next) = self.neighbour(node, key == Key::Left)
                {
                    self.select(Some(Selection::Widget(next)));
                }
            }
            Key::Enter | Key::Space => self.submit_selection(),
            _ => {}
        }
    }

    /// Characters typed into the field being edited, replacing its selection; the field's line type, character
    /// validation and character limit drop what it doesn't take.
    pub(crate) fn type_text(&mut self, text: &str) {
        let Some(edit) = &self.edit else {
            return;
        };
        let node = edit.node;
        let setup = self.input_setup(node);

        self.delete_selection(node);

        for character in text.chars() {
            if Self::accepts_character(&setup, character) {
                self.insert(node, &setup, character);
            }
        }

        self.reveal_caret();
    }

    /// `StandaloneInputModuleWithTab.Process` with a selection: the next of the explicit links (the previous with
    /// Shift), selected once it is valid; else `ScriptWindow.LateUpdate`'s Tab, which selects the first link while the
    /// window has focus.
    fn tab(&mut self, is_shift: bool) {
        match self.selection {
            Some(Selection::Widget(node)) => {
                if !self.is_navigation_enabled {
                    return;
                }

                if let Some(next) = self.neighbour(node, is_shift)
                    && self.is_active_in_hierarchy(next)
                    && self.is_interactable(next)
                {
                    self.edit = None;
                    self.selection = None;
                    self.select(Some(Selection::Widget(next)));
                }
            }
            Some(_) => {}
            None => {
                if self.has_focus
                    && let Some(&first) = self.focus_chain.first()
                {
                    self.select(Some(Selection::Widget(first)));
                }
            }
        }
    }

    /// Unity's Submit (Enter or Space) on the selection.
    fn submit_selection(&mut self) {
        match self.selection {
            Some(Selection::Widget(node)) => {
                if !self.is_interactable(node) {
                    return;
                }

                match self.nodes[node].kind {
                    GuiWidgetType::Button => self.raise(node, GuiEventType::Click),
                    GuiWidgetType::Checkbox => self.toggle(node),
                    GuiWidgetType::Dropdown => self.open_popup(node),
                    kind if kind.has_input() => self.begin_edit(node),
                    _ => {}
                }
            }
            Some(Selection::ListItem(node, index)) if self.is_interactable(node) => {
                self.toggle_item(node, index);
            }
            _ => {}
        }
    }

    /// `TMP_InputField.KeyPressed`: Enter submits single-line fields, and Escape restores the original text when
    /// configured.
    fn edit_key(&mut self, node: NodeId, key: Key, is_shift: bool) {
        let setup = self.input_setup(node);
        let Some(edit) = &mut self.edit else {
            return;
        };
        let length = self.nodes[node].input.chars().count();
        let (start, end) = (edit.caret.min(edit.anchor), edit.caret.max(edit.anchor));
        let move_caret = |edit: &mut crate::model::TextEdit, caret: usize| {
            edit.caret = caret;
            if !is_shift {
                edit.anchor = caret;
            }
        };

        match key {
            Key::Enter => {
                if setup.line_type == LineType::MultiLineNewline {
                    self.delete_selection(node);
                    if Self::accepts_character(&setup, '\n') {
                        self.insert(node, &setup, '\n');
                    }
                } else {
                    self.edit = None;
                    self.invalidate_layout();
                    if setup.has_submit {
                        self.raise(node, GuiEventType::Submit);
                    }
                }
            }
            Key::Escape => {
                let original = edit.original.clone();

                self.edit = None;
                if setup.restores_on_escape {
                    self.nodes[node].input = original;
                }

                self.invalidate_layout();
            }
            Key::Space => {
                self.delete_selection(node);
                if Self::accepts_character(&setup, ' ') {
                    self.insert(node, &setup, ' ');
                }
            }
            Key::Left => {
                let caret = if start != end && !is_shift {
                    start
                } else {
                    edit.caret.saturating_sub(1)
                };

                move_caret(edit, caret);
            }
            Key::Right => {
                let caret = if start != end && !is_shift {
                    end
                } else {
                    (edit.caret + 1).min(length)
                };

                move_caret(edit, caret);
            }
            Key::Home => move_caret(edit, 0),
            Key::End => move_caret(edit, length),
            Key::Backspace | Key::Delete => {
                if start != end {
                    self.delete_selection(node);
                } else if key == Key::Backspace && edit.caret > 0 {
                    edit.caret -= 1;
                    edit.anchor = edit.caret;

                    let caret = edit.caret;

                    self.remove_character(node, caret);
                } else if key == Key::Delete && edit.caret < length {
                    let caret = edit.caret;

                    self.remove_character(node, caret);
                }
            }
            Key::Tab | Key::Up | Key::Down => {}
        }

        self.invalidate_layout();
        self.reveal_caret();
    }

    fn popup_key(&mut self, dropdown: NodeId, key: Key) {
        let count = self.nodes[dropdown].items.len();
        let current = match self.selection {
            Some(Selection::PopupItem(_, index)) => index,
            _ => 0,
        };

        match key {
            Key::Up if current > 0 => {
                self.selection = Some(Selection::PopupItem(dropdown, current - 1));
            }
            Key::Down if current + 1 < count => {
                self.selection = Some(Selection::PopupItem(dropdown, current + 1));
            }
            Key::Enter | Key::Space => self.choose(dropdown, current),
            Key::Escape => self.close_popup(dropdown),
            _ => {}
        }
    }
}
