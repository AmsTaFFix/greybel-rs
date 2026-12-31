use serde::Serialize;

use crate::model::{GuiEventType, GuiWidgetType, ScriptWindow};

/// The model of a window as JSON for tests: the window, its widgets in tree order, the focus and the queue.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowSnapshot {
    pub window: i32,
    pub title: String,
    pub program: String,
    pub width: i32,
    pub height: i32,
    #[serde(rename = "isShown")]
    pub is_visible: bool,
    #[serde(rename = "isFocused")]
    pub has_focus: bool,
    pub widgets: Vec<WidgetSnapshot>,
    /// The ids in `ScriptWindow.widgets`' order, which event values follow.
    pub dictionary: Vec<String>,
    pub focus: Vec<String>,
    pub selection: Option<String>,
    pub edit: Option<String>,
    pub open_dropdown: Option<String>,
    #[serde(rename = "pendingEvents")]
    pub event_queue: Vec<(String, GuiEventType)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetSnapshot {
    pub id: String,
    pub kind: &'static str,
    pub parent: Option<String>,
    pub text: Option<String>,
    pub items: Option<Vec<String>>,
    pub value: Option<String>,
    pub progress: Option<f32>,
    pub is_visible: bool,
    pub is_enabled: bool,
    pub color: Option<String>,
    pub rect: Option<crate::layout::Rect>,
}

impl ScriptWindow {
    #[must_use]
    pub fn snapshot(&self) -> WindowSnapshot {
        let scene = self.scene();

        WindowSnapshot {
            window: self.window,
            title: self.title.clone(),
            program: self.program.clone(),
            width: self.width,
            height: self.height,
            is_visible: self.is_visible,
            has_focus: self.has_focus,
            widgets: self
                .tree_order()
                .into_iter()
                .map(|(node, _)| {
                    let widget = &self.nodes[node];

                    WidgetSnapshot {
                        id: widget.id.clone(),
                        kind: widget.kind.name(),
                        parent: widget.parent.map(|parent| self.nodes[parent].id.clone()),
                        text: widget.kind.has_label().then(|| widget.text.clone()),
                        items: matches!(widget.kind, GuiWidgetType::Dropdown | GuiWidgetType::List)
                            .then(|| widget.items.clone()),
                        value: widget.value(),
                        progress: (widget.kind == GuiWidgetType::Progress)
                            .then_some(widget.progress),
                        is_visible: widget.is_active,
                        is_enabled: widget.is_interactable,
                        color: Self::find_color(widget),
                        rect: scene.widget_rect(node),
                    }
                })
                .collect(),
            dictionary: self.widgets.keys().cloned().collect(),
            focus: self.focus_order().into_iter().map(str::to_owned).collect(),
            selection: self.selection_id().map(|(id, index)| match index {
                Some(index) => format!("{id}[{index}]"),
                None => id.to_owned(),
            }),
            edit: self.edit_target().map(str::to_owned),
            open_dropdown: self.open_dropdown().map(str::to_owned),
            event_queue: self
                .events
                .entries()
                .map(|(id, kind)| (id.to_owned(), kind))
                .collect(),
        }
    }
}
