#[cfg(feature = "image")]
use greybel_terminal_extension::Region;
use greyhack_text_mesh_assets::{TERMINAL_TEXT, TERMINAL_THEME, TEXT_ASSETS};
use text_mesh_core::LineSplitRule;
use text_mesh_layout::{Element, Layout, LayoutGeometry, TerminalLayout, TextLayout};
use text_mesh_webgl::{Mesh, MeshBuilder, SpriteSheet};

#[derive(Debug, Clone)]
pub struct ViewLine {
    text: String,
    layout: Layout,
    geometry: LayoutGeometry,
    top: f32,
}

#[derive(Debug, Clone)]
pub struct TerminalView {
    width: f32,
    height: f32,
    window_height: f32,
    offset_y: f32,
    scroll: f32,
    is_following: bool,
    lines: Vec<ViewLine>,
    sprites: SpriteSheet,
    split_rule: LineSplitRule,
}

impl TerminalView {
    pub const ANISOTROPY: u8 = 16;
    pub const SAMPLE_COUNT: u8 = 2;

    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            window_height: height,
            offset_y: 0.0,
            scroll: 0.0,
            is_following: true,
            lines: Vec::new(),
            sprites: SpriteSheet::from_asset(&TERMINAL_TEXT.font_set.sprites).unwrap_or_default(),
            split_rule: LineSplitRule::Game,
        }
    }

    #[must_use]
    pub const fn width(&self) -> f32 {
        self.width
    }

    #[must_use]
    pub const fn height(&self) -> f32 {
        self.height
    }

    #[must_use]
    pub const fn window_height(&self) -> f32 {
        self.window_height
    }

    #[must_use]
    pub const fn scroll(&self) -> f32 {
        self.scroll
    }

    #[must_use]
    pub const fn is_following(&self) -> bool {
        self.is_following
    }

    #[must_use]
    pub fn lines(&self) -> &[ViewLine] {
        &self.lines
    }

    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    #[must_use]
    pub fn content_height(&self) -> f32 {
        let padding = TERMINAL_TEXT.frame.padding;

        self.lines.last().map_or(2.0 * padding, |line| {
            line.top + line.layout.height + padding
        })
    }

    pub fn set_split_rule(&mut self, split_rule: LineSplitRule) {
        self.split_rule = split_rule;
    }

    pub fn set_follow(&mut self, follow: bool) {
        self.is_following = follow;
        self.clamp_scroll();
    }

    pub fn set_text(&mut self, text: &str) {
        let terminal = Self::create_terminal().with_split_rule(self.split_rule);
        let frame = terminal.frame();
        let mut previous = std::mem::take(&mut self.lines).into_iter();
        let mut top = frame.padding;

        for source in terminal.lines(text) {
            let line = match previous.next() {
                Some(line) if line.text == source => ViewLine { top, ..line },
                _ => {
                    let (layout, geometry) = terminal.layout_line(&source, self.width);

                    ViewLine {
                        text: source,
                        layout,
                        geometry,
                        top,
                    }
                }
            };

            top += line.layout.height + frame.item_gap;
            self.lines.push(line);
        }

        self.clamp_scroll();
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.resize_at(width, height, height, 0.0);
    }

    #[cfg(feature = "image")]
    pub fn resize_region(&mut self, width: f32, window_height: f32, region: &Region) {
        self.resize_at(width, region.text_height, window_height, region.text_y);
    }

    #[expect(
        clippy::float_cmp,
        reason = "An exact width comparison avoids relayout only when the viewport value is unchanged"
    )]
    fn resize_at(&mut self, width: f32, height: f32, window_height: f32, offset_y: f32) {
        self.height = height;
        self.window_height = window_height;
        self.offset_y = offset_y;
        if width != self.width {
            self.width = width;

            let text: Vec<String> = self.lines.iter().map(|line| line.text.clone()).collect();

            self.lines.clear();
            self.set_text(&text.join("\n"));
        }

        self.clamp_scroll();
    }

    pub fn scroll_by(&mut self, delta: f32) {
        let end = self.scroll_end();

        self.scroll = (self.scroll + delta).clamp(0.0, end);
        self.is_following = self.scroll >= end;
    }

    #[must_use]
    pub fn meshes(&self) -> Vec<Mesh> {
        let builder = MeshBuilder::new(&TERMINAL_TEXT.font_set, &self.sprites, TERMINAL_THEME.text);
        let padding = TERMINAL_TEXT.frame.padding;
        let (from, to) = (self.scroll - self.height, self.scroll + 2.0 * self.height);

        self.lines
            .iter()
            .filter(|line| line.top + line.layout.height > from && line.top < to)
            .flat_map(|line| {
                builder.build(
                    &line.layout,
                    &line.geometry,
                    [padding, line.top - self.scroll + self.offset_y],
                )
            })
            .collect()
    }

    #[must_use]
    pub fn measure_height_without_vertical_offsets(&self, line: &ViewLine) -> f32 {
        let terminal = Self::create_terminal();
        let text = terminal
            .component()
            .parse(&line.text)
            .without_vertical_offsets();

        terminal
            .measure_line_height(&text, self.width)
            .max(terminal.frame().item_min_height)
    }

    fn create_terminal() -> TerminalLayout<'static> {
        TerminalLayout::new(
            TextLayout::new(
                &TERMINAL_TEXT.font_set,
                &TEXT_ASSETS,
                &TERMINAL_TEXT.settings,
            ),
            TERMINAL_THEME.create_component(&TEXT_ASSETS),
            TERMINAL_TEXT.frame,
        )
    }

    fn scroll_end(&self) -> f32 {
        (self.content_height() - self.height).max(0.0)
    }

    fn clamp_scroll(&mut self) {
        let end = self.scroll_end();

        self.scroll = if self.is_following {
            end
        } else {
            self.scroll.clamp(0.0, end)
        };
        self.is_following = self.scroll >= end;
    }
}

impl ViewLine {
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub const fn layout(&self) -> &Layout {
        &self.layout
    }

    #[must_use]
    pub const fn top(&self) -> f32 {
        self.top
    }

    #[must_use]
    pub fn content_height(&self) -> f32 {
        self.layout
            .elements
            .iter()
            .filter_map(Self::find_content_extent)
            .map(|(_, bottom)| bottom)
            .fold(0.0, f32::max)
    }

    /// A `<mark>` spans the ascender to the descender, including spaces, as in Grey Hack.
    pub(crate) fn find_content_extent(element: &Element) -> Option<(f32, f32)> {
        let glyph = element.visible.then_some((element.top, element.bottom));
        let mark = element
            .style
            .highlight
            .filter(|highlight| highlight.a > 0)
            .map(|_| {
                (
                    element.ascender.min(element.descender),
                    element.ascender.max(element.descender),
                )
            });

        match (glyph, mark) {
            (Some((top, bottom)), Some((mark_top, mark_bottom))) => {
                Some((top.min(mark_top), bottom.max(mark_bottom)))
            }
            (extent, None) | (None, extent) => extent,
        }
    }
}
