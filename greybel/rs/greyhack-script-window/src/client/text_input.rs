use mono_regex::{NativeRegexEngine, RegexEngine, RegexOptions};

use crate::model::{NodeId, ScriptWindow};
use crate::style::{InputFieldSetup, LineType};

impl ScriptWindow {
    /// The text as typed: the field's line type and validation drop characters, its character limit cuts it.
    pub(crate) fn replace_text(&mut self, node: NodeId, text: &str) {
        let setup = self.input_setup(node);
        let mut input = String::new();

        for character in text.chars() {
            if Self::accepts_character(&setup, character) && !Self::is_full(&setup, &input) {
                input.push(character);
            }
        }

        if let Some(edit) = &mut self.edit
            && edit.node == node
        {
            edit.caret = input.chars().count();
            edit.anchor = edit.caret;
        }

        self.nodes[node].input = input;
        self.invalidate_layout();
    }

    /// `TMP_InputField.Validate` with the field's line type: a single-line field takes no line break or tab, and a
    /// `Regex` validation must match the character.
    pub(crate) fn accepts_character(setup: &InputFieldSetup, character: char) -> bool {
        if setup.line_type == LineType::SingleLine && matches!(character, '\n' | '\r' | '\t') {
            return false;
        }

        setup.regex.as_ref().is_none_or(|pattern| {
            NativeRegexEngine::default()
                .is_match(&character.to_string(), pattern, RegexOptions::empty())
                .unwrap_or(false)
        })
    }

    /// `characterLimit` counts UTF-16 units, as .NET's `string.Length`.
    fn is_full(setup: &InputFieldSetup, input: &str) -> bool {
        setup.character_limit > 0 && input.encode_utf16().count() >= setup.character_limit
    }

    pub(crate) fn insert(&mut self, node: NodeId, setup: &InputFieldSetup, character: char) {
        let input = &mut self.nodes[node].input;

        if Self::is_full(setup, input) {
            return;
        }

        let Some(edit) = &mut self.edit else {
            return;
        };
        let offset = input
            .char_indices()
            .nth(edit.caret)
            .map_or(input.len(), |(offset, _)| offset);

        input.insert(offset, character);
        edit.caret += 1;
        edit.anchor = edit.caret;
        self.invalidate_layout();
    }

    pub(crate) fn delete_selection(&mut self, node: NodeId) {
        let Some(edit) = &mut self.edit else {
            return;
        };
        let (start, end) = (edit.caret.min(edit.anchor), edit.caret.max(edit.anchor));

        if start == end {
            return;
        }

        let input = &mut self.nodes[node].input;
        let byte = |index: usize| {
            input
                .char_indices()
                .nth(index)
                .map_or(input.len(), |(offset, _)| offset)
        };
        let range = byte(start)..byte(end);

        input.replace_range(range, "");
        edit.caret = start;
        edit.anchor = start;
        self.invalidate_layout();
    }

    pub(crate) fn remove_character(&mut self, node: NodeId, caret: usize) {
        let input = &mut self.nodes[node].input;

        if let Some((offset, _)) = input.char_indices().nth(caret) {
            input.remove(offset);
            self.invalidate_layout();
        }
    }

    /// `TMP_InputField`'s text scroll retains the caret's line in the text viewport.
    pub(crate) fn reveal_caret(&mut self) {
        let Some(edit) = &self.edit else {
            return;
        };
        let node = edit.node;
        let caret = edit.caret;
        let scene = self.scene();
        let tree = &scene.tree;
        let Some(field) = scene.parts[node]
            .and_then(|parts| parts.input)
            .and_then(|field| tree.nodes[field].input_field)
        else {
            return;
        };
        let (Some(text), Some(viewport)) = (field.text, field.viewport) else {
            return;
        };
        let Some(content) = &tree.nodes[text].text else {
            return;
        };
        let engine = self.appearance.text();
        let rect = tree.nodes[text].rect;
        let placement = engine.place(&content.content, &content.style, &rect);
        let line_height = engine.line_height(&content.style.font, content.style.size);
        let Some(position) = Self::find_caret_positions(&placement, &rect, line_height)
            .get(caret)
            .copied()
        else {
            return;
        };
        let view = tree.nodes[viewport].rect;
        let scroll = self.nodes[node].scroll;

        if position.y < view.y {
            self.nodes[node].scroll = (scroll - (view.y - position.y)).max(0.0);
            self.invalidate_layout();
        } else if position.y + position.height > view.bottom() {
            self.nodes[node].scroll = scroll + (position.y + position.height - view.bottom());
            self.invalidate_layout();
        }
    }

    pub(crate) fn input_setup(&self, node: NodeId) -> InputFieldSetup {
        self.appearance.setup().input_field(self.nodes[node].kind)
    }
}
