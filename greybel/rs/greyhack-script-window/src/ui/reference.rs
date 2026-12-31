use crate::ui::{UiId, UiTree};

/// A reference of a component to another node of its prefab, resolved once the prefab is instantiated.
pub(crate) struct Reference {
    pub(crate) node: UiId,
    pub(crate) field: ReferenceField,
    pub(crate) path: String,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ReferenceField {
    TargetGraphic,
    ToggleGraphic,
    SliderFill,
    ScrollContent,
    ScrollViewport,
    ScrollScrollbar,
    ScrollbarHandle,
    InputViewport,
    InputText,
    InputPlaceholder,
    InputScrollbar,
    DropdownTemplate,
    DropdownCaption,
    DropdownItemText,
}

impl UiTree {
    pub(crate) fn set_reference(
        &mut self,
        node: UiId,
        field: ReferenceField,
        target: Option<UiId>,
    ) {
        let node = &mut self.nodes[node];

        match field {
            ReferenceField::TargetGraphic => {
                if let Some(selectable) = &mut node.selectable {
                    selectable.target = target;
                }
            }
            ReferenceField::ToggleGraphic => {
                if let Some(toggle) = &mut node.toggle {
                    toggle.graphic = target;
                }
            }
            ReferenceField::SliderFill => {
                if let Some(slider) = &mut node.slider {
                    slider.fill = target;
                }
            }
            ReferenceField::ScrollContent
            | ReferenceField::ScrollViewport
            | ReferenceField::ScrollScrollbar => {
                if let Some(scroll) = &mut node.scroll_rect {
                    match field {
                        ReferenceField::ScrollContent => scroll.content = target,
                        ReferenceField::ScrollViewport => scroll.viewport = target,
                        _ => scroll.scrollbar = target,
                    }
                }
            }
            ReferenceField::ScrollbarHandle => {
                if let Some(scrollbar) = &mut node.scrollbar {
                    scrollbar.handle = target;
                }
            }
            ReferenceField::InputViewport
            | ReferenceField::InputText
            | ReferenceField::InputPlaceholder
            | ReferenceField::InputScrollbar => {
                if let Some(input) = &mut node.input_field {
                    match field {
                        ReferenceField::InputViewport => input.viewport = target,
                        ReferenceField::InputText => input.text = target,
                        ReferenceField::InputPlaceholder => input.placeholder = target,
                        _ => input.scrollbar = target,
                    }
                }
            }
            ReferenceField::DropdownTemplate
            | ReferenceField::DropdownCaption
            | ReferenceField::DropdownItemText => {
                if let Some(dropdown) = &mut node.dropdown {
                    match field {
                        ReferenceField::DropdownTemplate => dropdown.template = target,
                        ReferenceField::DropdownCaption => dropdown.caption = target,
                        _ => dropdown.item_text = target,
                    }
                }
            }
        }
    }
}
