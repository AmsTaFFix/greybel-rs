use crate::layout::{Rect, UiLayout};
use crate::ui::{ScrollbarVisibility, UiId};

impl<'a> UiLayout<'a> {
    const SCROLL_VISIBILITY_EPSILON: f32 = 0.01;

    /// `ScrollRect.AutoHideAndExpandViewport` narrows the viewport when the scrollbar appears.
    pub(crate) fn arrange_scroll_rect(&mut self, node: UiId) {
        let Some(scroll) = self.tree.nodes[node].scroll_rect else {
            return;
        };
        let rect = self.tree.nodes[node].rect;
        let Some(viewport) = scroll.viewport else {
            return;
        };
        let expands_viewport = scroll.visibility == ScrollbarVisibility::AutoHideAndExpandViewport;
        let viewport_rect = if expands_viewport {
            rect
        } else {
            let transform = self.tree.nodes[viewport].transform;
            let (x, width) = Self::anchor_span(&transform, &rect, 0);
            let (y, height) = Self::anchor_span(&transform, &rect, 1);

            Rect::new(x, y, width, height)
        };
        let scrollbar_width = scroll.scrollbar.map_or(0.0, |scrollbar| {
            let transform = self.tree.nodes[scrollbar].transform;

            Self::anchor_span(&transform, &rect, 0).1
        });

        self.arrange(viewport, viewport_rect);

        let content_height = |layout: &Self| {
            scroll
                .content
                .map_or(0.0, |content| layout.tree.nodes[content].rect.height)
        };
        let requires_scrollbar =
            content_height(self) > viewport_rect.height + Self::SCROLL_VISIBILITY_EPSILON;

        if expands_viewport && requires_scrollbar && scroll.scrollbar.is_some() {
            self.arrange(
                viewport,
                Rect {
                    width: viewport_rect.width - scrollbar_width - scroll.spacing,
                    ..viewport_rect
                },
            );
        }

        let viewport_rect = self.tree.nodes[viewport].rect;
        let height = content_height(self);
        let range = (height - viewport_rect.height).max(0.0);
        let offset = (self.tree.nodes[node].scroll * range).clamp(0.0, range);

        if let Some(content) = scroll.content {
            self.tree.translate(content, 0.0, -offset);
        }

        if let Some(scrollbar) = scroll.scrollbar {
            if scroll.visibility != ScrollbarVisibility::Permanent {
                self.tree.nodes[scrollbar].is_active = range > Self::SCROLL_VISIBILITY_EPSILON;
            }

            let size = if height > 0.0 {
                (viewport_rect.height / height).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let value = if range > 0.0 {
                1.0 - offset / range
            } else {
                1.0
            };

            self.arrange_scrollbar(scrollbar, node, value, size);
        }
    }

    /// The scrollbar at `value` (1 at the top for a bottom-to-top bar) with a handle `size` of its length.
    pub(crate) fn arrange_scrollbar(
        &mut self,
        scrollbar: UiId,
        parent: UiId,
        value: f32,
        size: f32,
    ) {
        let parent_rect = self.tree.nodes[parent].rect;
        let transform = self.tree.nodes[scrollbar].transform;
        let (x, width) = Self::anchor_span(&transform, &parent_rect, 0);
        let (y, height) = Self::anchor_span(&transform, &parent_rect, 1);

        if let Some(bar) = &mut self.tree.nodes[scrollbar].scrollbar {
            bar.value = value;
            bar.size = size;

            let movement = value.clamp(0.0, 1.0) * (1.0 - size);
            let (min, max) = if bar.is_top_to_bottom {
                (1.0 - movement - size, 1.0 - movement)
            } else {
                (movement, movement + size)
            };

            if let Some(handle) = bar.handle {
                let handle = &mut self.tree.nodes[handle].transform;

                handle.anchor_min[1] = min;
                handle.anchor_max[1] = max;
            }
        }

        self.arrange(scrollbar, Rect::new(x, y, width, height));
    }

    /// `ScriptWidget.UpdateScrollbar` of the text fields below `root`: a text taller than the text viewport shows the
    /// field's scrollbar, sized to the share of the text the viewport shows.
    pub(crate) fn arrange_input_fields(&mut self, root: UiId) {
        let mut stack = vec![root];

        while let Some(node) = stack.pop() {
            let ui = &self.tree.nodes[node];

            stack.extend(
                ui.children
                    .iter()
                    .copied()
                    .filter(|&child| self.tree.nodes[child].is_active),
            );

            let Some(field) = ui.input_field else {
                continue;
            };
            let (Some(scrollbar), Some(text), Some(viewport)) =
                (field.scrollbar, field.text, field.viewport)
            else {
                continue;
            };
            let text_height = self.tree.nodes[text].text.as_ref().map_or(0.0, |content| {
                self.text.preferred_height(
                    &content.content,
                    &content.style,
                    self.tree.nodes[text].rect.width,
                )
            });
            let viewport_height = self.tree.nodes[viewport].rect.height;
            let has_overflow = text_height > viewport_height;
            let range = (text_height - viewport_height).max(0.0);
            let offset = self.tree.nodes[text].scroll.clamp(0.0, range);

            if let Some(group) = &mut self.tree.nodes[scrollbar].canvas_group {
                group.alpha = if has_overflow { 1.0 } else { 0.0 };
                group.blocks_raycasts = has_overflow;
            }

            self.tree.translate(text, 0.0, -offset);

            let size = if text_height > 0.0 {
                (viewport_height / text_height).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let value = if range > 0.0 { offset / range } else { 0.0 };

            self.arrange_scrollbar(scrollbar, node, value, size);
        }
    }
}
