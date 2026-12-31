use crate::layout::UiLayout;
use crate::ui::{UiGroup, UiId};

impl<'a> UiLayout<'a> {
    pub(crate) fn find_group_children(&self, node: UiId) -> Vec<UiId> {
        let mut children: Vec<UiId> = self.tree.nodes[node]
            .children
            .iter()
            .copied()
            .filter(|&child| {
                let ui = &self.tree.nodes[child];

                ui.is_active && !ui.element.is_some_and(|element| element.ignores_layout)
            })
            .collect();

        if self.tree.nodes[node]
            .group
            .is_some_and(|group| group.reverses_order)
        {
            children.reverse();
        }

        children
    }

    /// `HorizontalOrVerticalLayoutGroup.GetChildSizes`.
    fn measure_child(&self, child: UiId, group: UiGroup, axis: usize) -> [f32; 3] {
        let [min, ideal, flexible] = if group.controls_size[axis] {
            self.sizes[child]
        } else {
            let size = self.tree.nodes[child].transform.size_delta[axis];

            [size, size, 0.0]
        };

        [
            min,
            ideal,
            if group.expands_children[axis] {
                flexible.max(1.0)
            } else {
                flexible
            },
        ]
    }

    /// `HorizontalOrVerticalLayoutGroup.CalcAlongAxis`.
    pub(crate) fn calculate_group(&self, node: UiId, group: UiGroup, axis: usize) -> [f32; 3] {
        let padding = if axis == 0 {
            group.padding.horizontal()
        } else {
            group.padding.vertical()
        };
        let is_across = group.is_vertical ^ (axis == 1);
        let children = self.find_group_children(node);
        let mut total = [padding, padding, 0.0];

        for &child in &children {
            let [min, ideal, flexible] = self.measure_child(child, group, axis);

            if is_across {
                total[0] = total[0].max(min + padding);
                total[1] = total[1].max(ideal + padding);
                total[2] = total[2].max(flexible);
            } else {
                total[0] += min + group.spacing;
                total[1] += ideal + group.spacing;
                total[2] += flexible;
            }
        }

        if !is_across && !children.is_empty() {
            total[0] -= group.spacing;
            total[1] -= group.spacing;
        }

        total[1] = total[1].max(total[0]);

        total
    }

    /// `HorizontalOrVerticalLayoutGroup.SetChildrenAlongAxis`.
    pub(crate) fn place_group(
        &mut self,
        node: UiId,
        group: UiGroup,
        children: &[UiId],
        axis: usize,
    ) {
        let rect = self.tree.nodes[node].rect;
        let (size, origin, padding, start) = if axis == 0 {
            (
                rect.width,
                rect.x,
                group.padding.horizontal(),
                group.padding.left,
            )
        } else {
            (
                rect.height,
                rect.y,
                group.padding.vertical(),
                group.padding.top,
            )
        };
        let alignment = group.alignment[axis];
        let [total_min, total_ideal, total_flexible] = self.group_sizes[node];
        let start_offset = |cell_size: f32| start + (size - (cell_size + padding)) * alignment;

        if group.is_vertical ^ (axis == 1) {
            let inner = size - padding;

            for &child in children {
                let [min, ideal, flexible] = self.measure_child(child, group, axis);
                let cell_size = Self::clamp(inner, min, if flexible > 0.0 { size } else { ideal });
                let offset = start_offset(cell_size);

                self.set_in_cell(child, group, axis, origin + offset, cell_size, alignment);
            }

            return;
        }

        let mut position = start;
        let mut multiplier = 0.0;
        let surplus = size - total_ideal;

        if surplus > 0.0 {
            if total_flexible == 0.0 {
                position = start_offset(total_ideal - padding);
            } else if total_flexible > 0.0 {
                multiplier = surplus / total_flexible;
            }
        }

        #[expect(
            clippy::float_cmp,
            reason = "Unity compares the totals exactly to avoid dividing by zero"
        )]
        let lerp = if total_min == total_ideal {
            0.0
        } else {
            ((size - total_min) / (total_ideal - total_min)).clamp(0.0, 1.0)
        };

        for &child in children {
            let [min, ideal, flexible] = self.measure_child(child, group, axis);
            let child_size = min + (ideal - min) * lerp + flexible * multiplier;

            self.set_in_cell(child, group, axis, origin + position, child_size, alignment);
            position += child_size + group.spacing;
        }
    }

    /// `SetChildAlongAxis`: a controlled child takes the size, another retains its `sizeDelta` aligned in the cell.
    fn set_in_cell(
        &mut self,
        child: UiId,
        group: UiGroup,
        axis: usize,
        start: f32,
        size: f32,
        alignment: f32,
    ) {
        if group.controls_size[axis] {
            Self::set_span(&mut self.tree.nodes[child].rect, axis, start, size);
        } else {
            let own = self.tree.nodes[child].transform.size_delta[axis];

            Self::set_span(
                &mut self.tree.nodes[child].rect,
                axis,
                start + (size - own) * alignment,
                own,
            );
        }
    }
}
