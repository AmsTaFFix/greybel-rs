use crate::layout::Rect;
use crate::model::{HitTarget, NodeId, ScriptWindow, Selection};
use crate::render::{DisplayItem, DisplayList, EditorOverlay, HitPart, HitRegion};
use crate::scene::WindowScene;
use crate::style::Rgba;
use crate::ui::{ImageKind, UiId};

pub(crate) struct Paint {
    pub(crate) items: Vec<DisplayItem>,
    pub(crate) regions: Vec<(Rect, HitTarget)>,
    pub(crate) editor: Option<EditorOverlay>,
}

#[derive(Clone, Copy)]
struct Ancestry {
    clip: Option<Rect>,
    alpha: f32,
    allows_raycasts: bool,
    target: HitTarget,
}

/// A `Selectable`'s colour state.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SelectionState {
    Normal,
    Highlight,
    Press,
    Selection,
    Inactive,
}

pub(crate) struct Painter<'a> {
    pub(crate) window: &'a ScriptWindow,
    pub(crate) scene: &'a WindowScene,
    /// Each node's selectable whose target graphic it is, and its toggle whose graphic it is.
    tints: Vec<Option<UiId>>,
    toggles: Vec<Option<UiId>>,
    pub(crate) paint: Paint,
}

impl ScriptWindow {
    #[must_use]
    pub fn display_list(&self) -> DisplayList {
        let scene = self.scene();
        let paint = self.paint(&scene);
        let root = scene.tree.nodes[scene.root].rect;

        DisplayList {
            width: root.width,
            height: root.height,
            bounds: scene.bounds,
            items: paint.items,
            regions: paint
                .regions
                .iter()
                .map(|(rect, target)| HitRegion {
                    rect: *rect,
                    part: self.describe(*target),
                })
                .collect(),
            focus: self.focus_order().into_iter().map(str::to_owned).collect(),
            selection: self
                .selection
                .map(|selection| self.describe(Self::target_of(selection))),
            editor: paint.editor,
        }
    }

    /// What is under `point`: the topmost hit region.
    #[must_use]
    pub fn hit_test(&self, point: [f32; 2]) -> HitTarget {
        let scene = self.scene();

        self.paint(&scene)
            .regions
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains(point))
            .map_or(HitTarget::Body, |(_, target)| *target)
    }

    #[must_use]
    pub fn describe(&self, target: HitTarget) -> HitPart {
        let id = |node: NodeId| self.nodes[node].id.clone();

        match target {
            HitTarget::Close => HitPart::Close,
            HitTarget::Minimize => HitPart::Minimize,
            HitTarget::Maximize => HitPart::Maximize,
            HitTarget::Title => HitPart::Title,
            HitTarget::Body => HitPart::Body,
            HitTarget::Widget(node) => HitPart::Widget { id: id(node) },
            HitTarget::ListItem(node, index) => HitPart::ListItem {
                id: id(node),
                index,
            },
            HitTarget::PopupItem(node, index) => HitPart::PopupItem {
                id: id(node),
                index,
            },
            HitTarget::Blocker => HitPart::Blocker,
        }
    }

    pub(crate) const fn target_of(selection: Selection) -> HitTarget {
        match selection {
            Selection::Widget(node) => HitTarget::Widget(node),
            Selection::ListItem(node, index) => HitTarget::ListItem(node, index),
            Selection::PopupItem(node, index) => HitTarget::PopupItem(node, index),
        }
    }

    pub(crate) fn paint(&self, scene: &WindowScene) -> Paint {
        let count = scene.tree.nodes.len();
        let mut painter = Painter {
            window: self,
            scene,
            tints: vec![None; count],
            toggles: vec![None; count],
            paint: Paint {
                items: Vec::new(),
                regions: Vec::new(),
                editor: None,
            },
        };

        for (node, ui) in scene.tree.nodes.iter().enumerate() {
            if let Some(target) = ui
                .selectable
                .filter(|selectable| selectable.uses_color_tint)
                .and_then(|selectable| selectable.target)
            {
                painter.tints[target] = Some(node);
            }

            if let Some(graphic) = ui.toggle.and_then(|toggle| toggle.graphic) {
                painter.toggles[graphic] = Some(node);
            }
        }

        let start = Ancestry {
            clip: None,
            alpha: 1.0,
            allows_raycasts: true,
            target: HitTarget::Body,
        };

        for root in std::iter::once(scene.root).chain(scene.overlays.iter().copied()) {
            painter.draw(root, start);
        }

        painter.paint
    }
}

impl Painter<'_> {
    fn draw(&mut self, node: UiId, ancestry: Ancestry) {
        let tree = &self.scene.tree;
        let ui = &tree.nodes[node];

        if !ui.is_active {
            return;
        }

        let mut state = ancestry;

        if let Some(group) = ui.canvas_group {
            if group.ignores_parent_groups {
                state.alpha = group.alpha;
                state.allows_raycasts = group.blocks_raycasts;
            } else {
                state.alpha *= group.alpha;
                state.allows_raycasts &= group.blocks_raycasts;
            }
        }

        if let Some(target) = ui.target {
            state.target = target;
        }

        let fade = self.toggles[node]
            .and_then(|toggle| tree.nodes[toggle].toggle)
            .map_or(1.0, |toggle| if toggle.is_on { 1.0 } else { 0.0 });
        let tint = self.tints[node].map(|selectable| self.find_tint(selectable));

        if let Some(image) = ui.image.as_ref().filter(|image| image.is_enabled) {
            let mut color = image.color;

            if let Some(tint) = tint {
                color = color.multiply(tint);
            }

            color = color.fade(state.alpha * fade);

            if color.a > 0 && !ui.rect.is_empty() {
                self.paint
                    .items
                    .push(self.create_image(node, color, state.clip));
            }

            if image.is_raycast_target && state.allows_raycasts && state.alpha > 0.0 {
                self.add_region(ui.rect, state);
            }
        }

        if let Some(field) = ui.input_field
            && let Some(viewport) = field.viewport
        {
            self.set_editor_overlay(node, viewport);
        }

        if let Some(text) = ui.text.as_ref().filter(|text| text.is_enabled) {
            let mut style = text.style.clone();

            if let Some(tint) = tint {
                style.color = style.color.multiply(tint);
            }

            style.color = style.color.fade(state.alpha * fade);

            let is_edit_target = self.is_edit_viewport_child(node);

            if is_edit_target && !self.window.is_editor_native {
                self.add_edit_marks(node, state.clip);
            }

            if style.color.a > 0
                && !text.content.is_empty()
                && !(is_edit_target && self.window.is_editor_native)
            {
                self.paint.items.push(DisplayItem::Text {
                    rect: ui.rect,
                    text: text.content.clone(),
                    style,
                    clip: state.clip,
                });
            }

            if text.is_raycast_target && state.allows_raycasts && state.alpha > 0.0 {
                self.add_region(ui.rect, state);
            }
        }

        if let Some(padding) = ui.rect_mask {
            let mask = ui.rect.inset(&padding);

            state.clip = Some(state.clip.map_or(mask, |clip| clip.intersect(&mask)));
        }

        if ui.has_mask {
            state.clip = Some(state.clip.map_or(ui.rect, |clip| clip.intersect(&ui.rect)));
        }

        for &child in &ui.children {
            self.draw(child, state);
        }
    }

    fn add_region(&mut self, rect: Rect, state: Ancestry) {
        let rect = state.clip.map_or(rect, |clip| rect.intersect(&clip));

        if !rect.is_empty() {
            self.paint.regions.push((rect, state.target));
        }
    }

    fn create_image(&self, node: UiId, color: Rgba, clip: Option<Rect>) -> DisplayItem {
        let setup = self.window.appearance.setup();
        let ui = &self.scene.tree.nodes[node];
        let image = ui.image.as_ref().expect("an image");
        let sprite = image
            .sprite
            .as_ref()
            .and_then(|name| setup.sprites.get(name).map(|metrics| (name, metrics)));
        let Some((name, metrics)) = sprite else {
            return DisplayItem::Fill {
                rect: ui.rect,
                color,
                clip,
            };
        };
        let pixels_per_unit = metrics.pixels_per_unit / setup.canvas.reference_pixels_per_unit
            * image.pixels_per_unit_multiplier;
        let is_slice =
            image.kind == ImageKind::Slice && metrics.border.iter().any(|&border| border > 0.0);
        let mut border = metrics.border.map(|border| border / pixels_per_unit);

        // `Image.GetAdjustedBorders`: borders wider than the rectangle shrink in proportion.
        for (axis, size) in [(0, ui.rect.width), (1, ui.rect.height)] {
            let total = border[axis] + border[axis + 2];

            if total > size && total > 0.0 {
                let scale = size / total;

                border[axis] *= scale;
                border[axis + 2] *= scale;
            }
        }

        let padding = metrics.padding().map(|padding| padding / pixels_per_unit);

        DisplayItem::Sprite {
            rect: ui.rect,
            sprite: name.clone(),
            is_slice,
            padding,
            border,
            has_fill_center: image.has_fill_center,
            color,
            clip,
        }
    }

    /// `Selectable.DoStateTransition`'s colour: the state's colour of the block times its multiplier.
    fn find_tint(&self, selectable: UiId) -> Rgba {
        let tree = &self.scene.tree;
        let colors = tree.nodes[selectable]
            .selectable
            .expect("a selectable")
            .colors;
        let target = tree
            .ancestry(selectable)
            .find_map(|node| tree.nodes[node].target);
        let window = self.window;
        let state = if !tree.is_interactable(selectable) {
            SelectionState::Inactive
        } else if target.is_some() && window.press == target && window.hover == target {
            SelectionState::Press
        } else if target.is_some()
            && window.selection.map(ScriptWindow::target_of) == target
            && tree.nodes[selectable].target == target
        {
            SelectionState::Selection
        } else if target.is_some() && window.hover == target {
            SelectionState::Highlight
        } else {
            SelectionState::Normal
        };
        let color = match state {
            SelectionState::Normal => colors.normal,
            SelectionState::Highlight => colors.highlight,
            SelectionState::Press => colors.press,
            SelectionState::Selection => colors.selection,
            SelectionState::Inactive => colors.inactive,
        };

        Rgba::WHITE.tint(color, colors.multiplier)
    }
}
