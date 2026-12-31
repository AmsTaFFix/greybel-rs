use crate::layout::{Rect, UiLayout};
use crate::ui::UiId;

impl<'a> UiLayout<'a> {
    pub(crate) fn place(&mut self, node: UiId, axis: usize, scroll_rects: &mut Vec<UiId>) {
        let ui = &self.tree.nodes[node];

        if ui.scroll_rect.is_some() {
            scroll_rects.push(node);

            return;
        }

        let group = ui.group;
        let group_children = group
            .map(|_| self.find_group_children(node))
            .unwrap_or_default();

        for child in self.tree.nodes[node].children.clone() {
            if !self.tree.nodes[child].is_active || group_children.contains(&child) {
                continue;
            }

            self.place_by_anchors(child, node, axis);
        }

        if let Some(group) = group {
            self.place_group(node, group, &group_children, axis);
        }

        for child in self.tree.nodes[node].children.clone() {
            if self.tree.nodes[child].is_active {
                self.place(child, axis, scroll_rects);
            }
        }
    }

    /// A child placement by its anchors in its parent, then sized to its ideal size along an axis its
    /// `ContentSizeFitter` controls, with its pivot in place.
    fn place_by_anchors(&mut self, child: UiId, parent: UiId, axis: usize) {
        let parent_rect = self.tree.nodes[parent].rect;
        let transform = self.tree.nodes[child].transform;
        let (start, size) = Self::anchor_span(&transform, &parent_rect, axis);
        let (start, size) = if self.tree.nodes[child].fit[axis] {
            let ideal = self.find_sizes(child, axis)[1];
            let pivot = if axis == 0 {
                transform.pivot[0]
            } else {
                1.0 - transform.pivot[1]
            };
            let anchor = start + size * pivot;

            (anchor - ideal * pivot, ideal)
        } else {
            (start, size)
        };

        Self::set_span(&mut self.tree.nodes[child].rect, axis, start, size);
    }

    /// The span a `RectTransform` takes along an axis of its parent's rectangle, y down.
    pub(crate) fn anchor_span(
        transform: &crate::style::PrefabRect,
        parent: &Rect,
        axis: usize,
    ) -> (f32, f32) {
        let offset_min =
            transform.anchored_position[axis] - transform.size_delta[axis] * transform.pivot[axis];
        let offset_max = transform.anchored_position[axis]
            + transform.size_delta[axis] * (1.0 - transform.pivot[axis]);

        if axis == 0 {
            let left = parent.x + transform.anchor_min[0] * parent.width + offset_min;
            let right = parent.x + transform.anchor_max[0] * parent.width + offset_max;

            (left, right - left)
        } else {
            let bottom = transform.anchor_min[1] * parent.height + offset_min;
            let top = transform.anchor_max[1] * parent.height + offset_max;

            (parent.y + parent.height - top, top - bottom)
        }
    }

    pub(crate) fn set_span(rect: &mut Rect, axis: usize, start: f32, size: f32) {
        if axis == 0 {
            rect.x = start;
            rect.width = size;
        } else {
            rect.y = start;
            rect.height = size;
        }
    }
}
