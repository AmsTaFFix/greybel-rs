use crate::layout::Rect;
use crate::model::ScriptWindow;
use crate::render::{DisplayItem, EditorOverlay, Painter};
use crate::style::LineType;
use crate::ui::UiId;

impl Painter<'_> {
    pub(crate) fn set_editor_overlay(&mut self, field: UiId, viewport: UiId) {
        let window = self.window;
        let Some(edit) = &window.edit else {
            return;
        };
        let Some(parts) = self.scene.parts.get(edit.node).copied().flatten() else {
            return;
        };

        if parts.input != Some(field) {
            return;
        }

        let tree = &self.scene.tree;
        let Some(text) = tree.nodes[field].input_field.and_then(|field| field.text) else {
            return;
        };
        let Some(content) = &tree.nodes[text].text else {
            return;
        };
        let widget = &window.nodes[edit.node];
        let setup = window.appearance.setup().input_field(widget.kind);
        let viewport_rect = tree.nodes[viewport].rect;
        let clip = tree.nodes[viewport]
            .rect_mask
            .map_or(viewport_rect, |padding| viewport_rect.inset(&padding));

        self.paint.editor = Some(EditorOverlay {
            id: widget.id.clone(),
            rect: tree.nodes[text].rect,
            clip,
            text: widget.input.clone(),
            caret: edit.caret,
            anchor: edit.anchor,
            is_password: setup.mask.is_some(),
            is_multiline: setup.line_type == LineType::MultiLineNewline,
            character_limit: setup.character_limit,
            style: content.style.clone(),
            caret_color: setup.caret,
            caret_width: setup.caret_width,
            selection_color: setup.selection,
        });
    }

    pub(crate) fn is_edit_viewport_child(&self, node: UiId) -> bool {
        self.paint.editor.is_some()
            && self.window.edit.as_ref().is_some_and(|edit| {
                self.scene
                    .parts
                    .get(edit.node)
                    .copied()
                    .flatten()
                    .and_then(|parts| parts.input)
                    .and_then(|field| self.scene.tree.nodes[field].input_field)
                    .and_then(|field| field.text)
                    == Some(node)
            })
    }

    /// The caret and selection of the field being edited, under its text as TextMesh Pro draws its `Caret` object.
    pub(crate) fn add_edit_marks(&mut self, text: UiId, clip: Option<Rect>) {
        let Some(editor) = &self.paint.editor else {
            return;
        };
        let engine = self.window.appearance.text();
        let ui = &self.scene.tree.nodes[text];
        let Some(content) = &ui.text else {
            return;
        };
        let placement = engine.place(&content.content, &content.style, &ui.rect);
        let line_height = engine.line_height(&content.style.font, content.style.size);
        let positions = ScriptWindow::find_caret_positions(&placement, &ui.rect, line_height);
        let (start, end) = (
            editor.caret.min(editor.anchor),
            editor.caret.max(editor.anchor),
        );
        let clip = Some(clip.map_or(editor.clip, |clip| clip.intersect(&editor.clip)));

        if start == end {
            if let Some(position) = positions.get(editor.caret) {
                self.paint.items.push(DisplayItem::Fill {
                    rect: Rect::new(position.x, position.y, editor.caret_width, position.height),
                    color: editor.caret_color,
                    clip,
                });
            }

            return;
        }

        for index in start..end {
            let (Some(from), Some(to)) = (positions.get(index), positions.get(index + 1)) else {
                continue;
            };
            let right = if (to.y - from.y).abs() < f32::EPSILON {
                to.x
            } else {
                from.right
            };

            self.paint.items.push(DisplayItem::Fill {
                rect: Rect::new(from.x, from.y, (right - from.x).max(0.0), from.height),
                color: editor.selection_color,
                clip,
            });
        }
    }
}

/// Where the caret goes before a character: its left edge and line, with the right edge of the character.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CaretPosition {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) height: f32,
    pub(crate) right: f32,
}

impl ScriptWindow {
    /// The caret positions before each character of a placement text and after its last.
    pub(crate) fn find_caret_positions(
        placement: &crate::text::TextPlacement,
        rect: &Rect,
        line_height: f32,
    ) -> Vec<CaretPosition> {
        let layout = &placement.layout;
        let line_box = |line: usize| {
            layout.lines.get(line).map_or((0.0, line_height), |line| {
                (-line.ascender, line.ascender - line.descender)
            })
        };
        let mut positions: Vec<CaretPosition> = layout
            .elements
            .iter()
            .map(|element| {
                let (top, height) = line_box(element.line);

                CaretPosition {
                    x: rect.x + element.origin,
                    y: rect.y + top,
                    height,
                    right: rect.x + element.advance,
                }
            })
            .collect();
        let end = positions.last().map_or_else(
            || {
                let (top, height) = line_box(0);

                CaretPosition {
                    x: rect.x,
                    y: rect.y + top,
                    height,
                    right: rect.x,
                }
            },
            |last| CaretPosition {
                x: last.right,
                ..*last
            },
        );

        positions.push(end);

        positions
    }
}
