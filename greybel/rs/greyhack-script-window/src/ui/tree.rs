use serde_json::Value;

use crate::layout::{Padding, Rect};
use crate::style::PrefabNode;
use crate::ui::{
    Reference, ReferenceField, ScrollbarVisibility, UiCanvasGroup, UiDropdown, UiInputField,
    UiNode, UiScrollRect, UiScrollbar, UiSelectable, UiSlider, UiToggle,
};

pub(crate) type UiId = usize;

/// Instantiated prefabs as Unity has them at runtime: GameObjects with their `RectTransform` and the components the
/// window draws, lays out and tints.
#[derive(Debug, Clone, Default)]
pub(crate) struct UiTree {
    pub(crate) nodes: Vec<UiNode>,
}

impl UiTree {
    /// Instantiates a prefab under `parent` and resolves its references from the prefab's root.
    pub(crate) fn instantiate(&mut self, prefab: &PrefabNode, parent: Option<UiId>) -> UiId {
        let mut references = Vec::new();
        let root = self.add_node(prefab, parent, &mut references);

        for reference in references {
            let target = self.find(root, reference.path.split('#').next().unwrap_or_default());

            self.set_reference(reference.node, reference.field, target);
        }

        root
    }

    /// `Object.Instantiate` of an instantiated node: references inside the copy point into the copy.
    pub(crate) fn clone_subtree(&mut self, source: UiId, parent: UiId) -> UiId {
        let mut mapping = Vec::new();
        let root = self.copy_node(source, Some(parent), &mut mapping);
        let remap = |id: Option<UiId>| {
            id.map(|id| {
                mapping
                    .iter()
                    .find(|(from, _)| *from == id)
                    .map_or(id, |(_, to)| *to)
            })
        };

        for &(_, copy) in &mapping {
            let node = &mut self.nodes[copy];

            if let Some(selectable) = &mut node.selectable {
                selectable.target = remap(selectable.target);
            }

            if let Some(toggle) = &mut node.toggle {
                toggle.graphic = remap(toggle.graphic);
            }

            if let Some(slider) = &mut node.slider {
                slider.fill = remap(slider.fill);
            }

            if let Some(scroll) = &mut node.scroll_rect {
                scroll.content = remap(scroll.content);
                scroll.viewport = remap(scroll.viewport);
                scroll.scrollbar = remap(scroll.scrollbar);
            }

            if let Some(scrollbar) = &mut node.scrollbar {
                scrollbar.handle = remap(scrollbar.handle);
            }

            if let Some(field) = &mut node.input_field {
                field.viewport = remap(field.viewport);
                field.text = remap(field.text);
                field.placeholder = remap(field.placeholder);
                field.scrollbar = remap(field.scrollbar);
            }

            if let Some(dropdown) = &mut node.dropdown {
                dropdown.template = remap(dropdown.template);
                dropdown.caption = remap(dropdown.caption);
                dropdown.item_text = remap(dropdown.item_text);
            }
        }

        root
    }

    /// The node at a `/`-separated path of child names below `root`.
    pub(crate) fn find(&self, root: UiId, path: &str) -> Option<UiId> {
        path.split('/')
            .filter(|name| !name.is_empty())
            .try_fold(root, |node, name| {
                self.nodes[node]
                    .children
                    .iter()
                    .copied()
                    .find(|&child| self.nodes[child].name == name)
            })
    }

    /// The node and its ancestors.
    pub(crate) fn ancestry(&self, node: UiId) -> impl Iterator<Item = UiId> + '_ {
        std::iter::successors(Some(node), |&current| self.nodes[current].parent)
    }

    pub(crate) fn is_active_in_hierarchy(&self, node: UiId) -> bool {
        self.ancestry(node)
            .all(|current| self.nodes[current].is_active)
    }

    /// The node's `CanvasGroup`s from the node up, until one that ignores its parents.
    pub(crate) fn canvas_groups(&self, node: UiId) -> impl Iterator<Item = UiCanvasGroup> + '_ {
        let mut is_complete = false;

        self.ancestry(node)
            .filter_map(|current| self.nodes[current].canvas_group)
            .take_while(move |group| {
                let is_taken = !is_complete;

                is_complete |= group.ignores_parent_groups;

                is_taken
            })
    }

    /// `Selectable.IsInteractable`: the selectable and every `CanvasGroup` over it allow interaction.
    pub(crate) fn is_interactable(&self, node: UiId) -> bool {
        self.nodes[node]
            .selectable
            .is_some_and(|selectable| selectable.is_interactable)
            && self.canvas_groups(node).all(|group| group.is_interactable)
    }

    pub(crate) fn translate(&mut self, node: UiId, x: f32, y: f32) {
        self.nodes[node].rect = self.nodes[node].rect.offset(x, y);

        for child in self.nodes[node].children.clone() {
            self.translate(child, x, y);
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "One block per component the window reads"
    )]
    fn add_node(
        &mut self,
        prefab: &PrefabNode,
        parent: Option<UiId>,
        references: &mut Vec<Reference>,
    ) -> UiId {
        let id = self.nodes.len();
        let components = &prefab.components;
        let mut node = UiNode {
            name: prefab.name.clone(),
            parent,
            children: Vec::new(),
            is_active: prefab.active,
            transform: prefab.rect,
            rect: Rect::default(),
            image: Self::read_image(components),
            text: Self::read_text(components),
            element: Self::read_element(components),
            group: Self::read_group(components),
            fit: Self::read_fit(components),
            canvas_group: Self::read_canvas_group(components),
            selectable: None,
            toggle: None,
            slider: None,
            scroll_rect: None,
            scrollbar: None,
            input_field: None,
            dropdown: None,
            rect_mask: Self::component(components, "RectMask2D").map(|mask| {
                let read = |name: &str| Self::read_inner(mask, "padding", name);

                Padding::new(read("x"), read("z"), read("w"), read("y"))
            }),
            has_mask: Self::component(components, "Mask").is_some(),
            target: None,
            scroll: 0.0,
        };
        let mut refer = |field: ReferenceField, value: Option<&Value>| {
            if let Some(path) = value.and_then(Value::as_str) {
                references.push(Reference {
                    node: id,
                    field,
                    path: path.to_owned(),
                });
            }
        };

        for kind in [
            "Button",
            "Toggle",
            "TMP_InputField",
            "TMP_Dropdown",
            "Scrollbar",
            "Slider",
        ] {
            if let Some(selectable) = Self::component(components, kind) {
                node.selectable = Some(UiSelectable {
                    uses_color_tint: selectable.get("transition").and_then(Value::as_str)
                        == Some("ColorTint"),
                    colors: Self::read_colors(selectable),
                    is_interactable: Self::read_flag(selectable, "interactable"),
                    target: None,
                });
                refer(
                    ReferenceField::TargetGraphic,
                    selectable.get("targetGraphic"),
                );
            }
        }

        if let Some(toggle) = Self::component(components, "Toggle") {
            node.toggle = Some(UiToggle {
                graphic: None,
                is_on: Self::read_flag(toggle, "isOn"),
            });
            refer(ReferenceField::ToggleGraphic, toggle.get("graphic"));
        }

        if let Some(slider) = Self::component(components, "Slider") {
            node.slider = Some(UiSlider {
                fill: None,
                value: Self::read(slider, "value"),
                min: Self::read(slider, "minValue"),
                max: Self::read(slider, "maxValue"),
            });
            refer(ReferenceField::SliderFill, slider.get("fillRect"));
        }

        if let Some(scroll) = Self::component(components, "ScrollRect") {
            node.scroll_rect = Some(UiScrollRect {
                content: None,
                viewport: None,
                scrollbar: None,
                visibility: match scroll
                    .get("verticalScrollbarVisibility")
                    .and_then(Value::as_str)
                {
                    Some("AutoHide") => ScrollbarVisibility::AutoHide,
                    Some("AutoHideAndExpandViewport") => {
                        ScrollbarVisibility::AutoHideAndExpandViewport
                    }
                    _ => ScrollbarVisibility::Permanent,
                },
                spacing: Self::read(scroll, "verticalScrollbarSpacing"),
                sensitivity: Self::read(scroll, "scrollSensitivity"),
            });
            refer(ReferenceField::ScrollContent, scroll.get("content"));
            refer(ReferenceField::ScrollViewport, scroll.get("viewport"));
            refer(
                ReferenceField::ScrollScrollbar,
                scroll.get("verticalScrollbar"),
            );
        }

        if let Some(scrollbar) = Self::component(components, "Scrollbar") {
            node.scrollbar = Some(UiScrollbar {
                handle: None,
                is_top_to_bottom: scrollbar.get("direction").and_then(Value::as_str)
                    == Some("TopToBottom"),
                value: Self::read(scrollbar, "value"),
                size: Self::read(scrollbar, "size"),
            });
            refer(ReferenceField::ScrollbarHandle, scrollbar.get("handleRect"));
        }

        if let Some(field) = Self::component(components, "TMP_InputField") {
            node.input_field = Some(UiInputField {
                viewport: None,
                text: None,
                placeholder: None,
                scrollbar: None,
            });
            refer(ReferenceField::InputViewport, field.get("textViewport"));
            refer(ReferenceField::InputText, field.get("textComponent"));
            refer(ReferenceField::InputPlaceholder, field.get("placeholder"));
            refer(
                ReferenceField::InputScrollbar,
                field.get("verticalScrollbar"),
            );
        }

        if let Some(dropdown) = Self::component(components, "TMP_Dropdown") {
            node.dropdown = Some(UiDropdown {
                template: None,
                caption: None,
                item_text: None,
            });
            refer(ReferenceField::DropdownTemplate, dropdown.get("template"));
            refer(ReferenceField::DropdownCaption, dropdown.get("captionText"));
            refer(ReferenceField::DropdownItemText, dropdown.get("itemText"));
        }

        self.nodes.push(node);

        if let Some(parent) = parent {
            self.nodes[parent].children.push(id);
        }

        for child in &prefab.children {
            self.add_node(child, Some(id), references);
        }

        id
    }

    fn copy_node(
        &mut self,
        source: UiId,
        parent: Option<UiId>,
        mapping: &mut Vec<(UiId, UiId)>,
    ) -> UiId {
        let id = self.nodes.len();
        let mut node = self.nodes[source].clone();

        node.parent = parent;
        node.children = Vec::new();
        self.nodes.push(node);
        mapping.push((source, id));

        if let Some(parent) = parent {
            self.nodes[parent].children.push(id);
        }

        for child in self.nodes[source].children.clone() {
            self.copy_node(child, Some(id), mapping);
        }

        id
    }
}
