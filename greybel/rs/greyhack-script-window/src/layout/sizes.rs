use crate::layout::Rect;
use crate::style::WindowSetup;
use crate::text::TextEngine;
use crate::ui::{ImageKind, UiId, UiTree};

/// Unity UI's auto layout: `RectTransform` anchoring, `LayoutUtility`'s combination of the `ILayoutElement`s,
/// `HorizontalOrVerticalLayoutGroup`'s calculation and placement, `ContentSizeFitter`, and a `ScrollRect`'s viewport
/// and scrollbar. Like `LayoutRebuilder`, it calculates widths bottom up, sets them top down, and then does the same
/// for heights, so a text's ideal height is taken at the width it was given. A `ScrollRect` (whose own sizes are
/// unset) lays out its content as a layout root of its own once its rectangle is known.
pub(crate) struct UiLayout<'a> {
    pub(crate) tree: &'a mut UiTree,
    setup: &'a WindowSetup,
    pub(crate) text: &'a TextEngine,
    /// Each node's min, ideal and flexible size along the axis of the current pass.
    pub(crate) sizes: Vec<[f32; 3]>,
    pub(crate) group_sizes: Vec<[f32; 3]>,
}

impl<'a> UiLayout<'a> {
    pub(crate) fn new(tree: &'a mut UiTree, setup: &'a WindowSetup, text: &'a TextEngine) -> Self {
        let count = tree.nodes.len();

        Self {
            tree,
            setup,
            text,
            sizes: vec![[0.0; 3]; count],
            group_sizes: vec![[0.0; 3]; count],
        }
    }

    pub(crate) fn arrange(&mut self, root: UiId, rect: Rect) {
        let count = self.tree.nodes.len();

        self.sizes.resize(count, [0.0; 3]);
        self.group_sizes.resize(count, [0.0; 3]);
        self.tree.nodes[root].rect = rect;

        let mut scroll_rects = Vec::new();

        for axis in 0..2 {
            self.calculate(root, axis);
            self.place(root, axis, &mut scroll_rects);
        }

        scroll_rects.dedup();

        for node in scroll_rects {
            self.arrange_scroll_rect(node);
        }

        self.arrange_input_fields(root);
    }

    /// `LayoutUtility`'s min, ideal and flexible size of a laid out node along `axis`.
    pub(crate) fn find_sizes(&mut self, node: UiId, axis: usize) -> [f32; 3] {
        self.calculate(node, axis);

        self.sizes[node]
    }

    fn calculate(&mut self, node: UiId, axis: usize) {
        if self.tree.nodes[node].scroll_rect.is_some() {
            self.sizes[node] = self.combine(node, axis, None);

            return;
        }

        for child in self.tree.nodes[node].children.clone() {
            if self.tree.nodes[child].is_active {
                self.calculate(child, axis);
            }
        }

        let group = self.tree.nodes[node]
            .group
            .map(|group| self.calculate_group(node, group, axis));

        if let Some(sizes) = group {
            self.group_sizes[node] = sizes;
        }

        self.sizes[node] = self.combine(node, axis, group);
    }

    /// `LayoutUtility.GetLayoutProperty` over the node's enabled `ILayoutElement`s: a `LayoutElement` (priority 1),
    /// and a layout group, a text or an image (priority 0). The highest priority with a set value wins, and the largest
    /// value among those of that priority; the ideal size is at least the min size.
    fn combine(&self, node: UiId, axis: usize, group: Option<[f32; 3]>) -> [f32; 3] {
        let ui = &self.tree.nodes[node];
        let mut sources: Vec<(i32, [f32; 3])> = Vec::new();

        if let Some(element) = ui.element.filter(|element| !element.ignores_layout) {
            sources.push((
                1,
                [
                    element.min[axis],
                    element.ideal[axis],
                    element.flexible[axis],
                ],
            ));
        }

        if let Some(sizes) = group {
            sources.push((0, sizes));
        }

        if let Some(text) = ui.text.as_ref().filter(|text| text.is_enabled) {
            let ideal = if axis == 0 {
                self.text.preferred_width(&text.content, &text.style)
            } else {
                self.text
                    .preferred_height(&text.content, &text.style, ui.rect.width)
            };

            sources.push((0, [0.0, ideal, -1.0]));
        }

        if ui.image.as_ref().is_some_and(|image| image.is_enabled) {
            sources.push((0, [0.0, self.find_image_size(node, axis), -1.0]));
        }

        if ui.scroll_rect.is_some() {
            sources.push((-1, [-1.0, -1.0, -1.0]));
        }

        let property = |index: usize, default: f32| {
            let mut value = default;
            let mut priority = i32::MIN;

            for (source, sizes) in &sources {
                let size = sizes[index];

                if size < 0.0 {
                    continue;
                }

                if *source > priority {
                    value = size;
                    priority = *source;
                } else if *source == priority && size > value {
                    value = size;
                }
            }

            value
        };
        let min = property(0, 0.0);

        [min, property(1, 0.0).max(min), property(2, 0.0)]
    }

    /// `Image.preferredWidth`: a sliced sprite's border, or a simple sprite's size, in canvas units.
    fn find_image_size(&self, node: UiId, axis: usize) -> f32 {
        let Some(image) = &self.tree.nodes[node].image else {
            return 0.0;
        };
        let Some(sprite) = image
            .sprite
            .as_deref()
            .and_then(|name| self.setup.sprites.get(name))
        else {
            return 0.0;
        };
        let pixels_per_unit = sprite.pixels_per_unit / self.setup.canvas.reference_pixels_per_unit
            * image.pixels_per_unit_multiplier;
        #[expect(clippy::cast_precision_loss, reason = "Sprite sizes are small")]
        let pixels = match image.kind {
            ImageKind::Slice | ImageKind::Tile => {
                if axis == 0 {
                    sprite.border[0] + sprite.border[2]
                } else {
                    sprite.border[1] + sprite.border[3]
                }
            }
            ImageKind::Simple | ImageKind::Fill => sprite.size[axis] as f32,
        };

        pixels / pixels_per_unit
    }

    /// `Mathf.Clamp`, which tests the minimum first.
    pub(crate) fn clamp(value: f32, min: f32, max: f32) -> f32 {
        if value < min {
            min
        } else if value > max {
            max
        } else {
            value
        }
    }
}
