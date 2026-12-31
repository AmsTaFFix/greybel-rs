use text_mesh_core::{LineSplitRule, TerminalOutput, Text, TextComponent};

use crate::layout::{Layout, LayoutGeometry};
use crate::text_layout::TextLayout;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalFrame {
    pub padding: f32,
    pub item_gap: f32,
    pub item_min_height: f32,
    /// Width of the terminal the list's viewport gives up to the vertical scrollbar.
    pub viewport_inset: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TerminalItem {
    pub top: f32,
    pub layout: Layout,
}

#[derive(Debug, Clone, Copy)]
pub struct TerminalLayout<'a> {
    text: TextLayout<'a>,
    component: TextComponent<'a>,
    frame: TerminalFrame,
    split_rule: LineSplitRule,
}

impl<'a> TerminalLayout<'a> {
    #[must_use]
    pub const fn new(
        text: TextLayout<'a>,
        component: TextComponent<'a>,
        frame: TerminalFrame,
    ) -> Self {
        Self {
            text,
            component,
            frame,
            split_rule: LineSplitRule::Game,
        }
    }

    #[must_use]
    pub const fn with_split_rule(self, split_rule: LineSplitRule) -> Self {
        Self { split_rule, ..self }
    }

    #[must_use]
    pub fn lines(&self, output: &str) -> Vec<String> {
        TerminalOutput::new(output)
            .with_split_rule(self.split_rule)
            .lines()
    }

    #[must_use]
    pub fn layout(&self, output: &str, width: f32) -> Vec<TerminalItem> {
        self.layout_with_geometry(output, width)
            .into_iter()
            .map(|(item, _)| item)
            .collect()
    }

    #[must_use]
    pub fn layout_with_geometry(
        &self,
        output: &str,
        width: f32,
    ) -> Vec<(TerminalItem, LayoutGeometry)> {
        let mut top = self.frame.padding;
        let mut items = Vec::new();

        for line in self.lines(output) {
            let (layout, geometry) = self.layout_line(&line, width);
            let height = layout.height;

            items.push((TerminalItem { top, layout }, geometry));
            top += height + self.frame.item_gap;
        }

        items
    }

    #[must_use]
    pub fn layout_line(&self, line: &str, width: f32) -> (Layout, LayoutGeometry) {
        let text = self.component.parse(line);

        self.text.layout_with_min_height(
            &text,
            self.resolve_text_width(width),
            self.frame.item_min_height,
        )
    }

    #[must_use]
    pub fn measure_line_height(&self, text: &Text, width: f32) -> f32 {
        self.text
            .preferred_height(text, self.resolve_text_width(width))
    }

    #[must_use]
    pub const fn component(&self) -> TextComponent<'a> {
        self.component
    }

    fn resolve_text_width(&self, width: f32) -> f32 {
        width - self.frame.viewport_inset - 2.0 * self.frame.padding
    }

    #[must_use]
    pub const fn frame(&self) -> TerminalFrame {
        self.frame
    }

    #[must_use]
    pub fn height(&self, items: &[TerminalItem]) -> f32 {
        items.last().map_or(2.0 * self.frame.padding, |item| {
            item.top + item.layout.height + self.frame.padding
        })
    }
}
