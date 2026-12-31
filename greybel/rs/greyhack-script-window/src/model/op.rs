use serde::{Deserialize, Serialize};

use crate::model::{GuiOpType, GuiWidgetType};

/// One change of `ScriptGui.GuiOp`, with the game's field names and types, so the game's JSON (`IdProcess.GuiOps`,
/// and `GuiOpsClientRpc` once unzipped) decodes into it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GuiOp {
    pub op: GuiOpType,
    pub window: i32,
    pub id: Option<String>,
    pub widget: GuiWidgetType,
    pub parent: Option<String>,
    pub text: Option<String>,
    pub value: Option<String>,
    pub items: Option<Vec<String>>,
    pub width: i32,
    pub height: i32,
    pub rows: i32,
    pub enabled: Option<bool>,
    pub visible: Option<bool>,
    pub color: Option<String>,
    pub program: Option<String>,
}

impl GuiOp {
    pub fn parse(json: &str) -> Result<Vec<Self>, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// `JsonConvert.SerializeObject(List<GuiOp>)`: every field in declaration order, nulls written, enums as numbers.
    #[must_use]
    pub fn write(ops: &[Self]) -> String {
        serde_json::to_string(ops).expect("a GuiOp list serializes")
    }

    #[must_use]
    pub fn create_window(window: i32, title: &str, program: &str, width: i32, height: i32) -> Self {
        Self {
            op: GuiOpType::CreateWindow,
            window,
            text: Some(title.to_owned()),
            program: Some(program.to_owned()),
            width,
            height,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn add_widget(window: i32, id: &str, widget: GuiWidgetType, parent: Option<&str>) -> Self {
        Self {
            op: GuiOpType::AddWidget,
            window,
            id: Some(id.to_owned()),
            widget,
            parent: parent.map(str::to_owned),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn set_widget(window: i32, id: &str) -> Self {
        Self {
            op: GuiOpType::SetWidget,
            window,
            id: Some(id.to_owned()),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn show_window(window: i32) -> Self {
        Self {
            op: GuiOpType::ShowWindow,
            window,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn close_window(window: i32) -> Self {
        Self {
            op: GuiOpType::CloseWindow,
            window,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn remove_widget(window: i32, id: &str) -> Self {
        Self {
            op: GuiOpType::RemoveWidget,
            window,
            id: Some(id.to_owned()),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_text(self, text: &str) -> Self {
        Self {
            text: Some(text.to_owned()),
            ..self
        }
    }

    #[must_use]
    pub fn with_value(self, value: &str) -> Self {
        Self {
            value: Some(value.to_owned()),
            ..self
        }
    }

    #[must_use]
    pub fn with_items(self, items: &[&str]) -> Self {
        Self {
            items: Some(items.iter().map(|item| (*item).to_owned()).collect()),
            ..self
        }
    }

    #[must_use]
    pub fn with_rows(self, rows: i32) -> Self {
        Self { rows, ..self }
    }

    #[must_use]
    pub fn with_interactable(self, enabled: bool) -> Self {
        Self {
            enabled: Some(enabled),
            ..self
        }
    }

    #[must_use]
    pub fn with_visible(self, visible: bool) -> Self {
        Self {
            visible: Some(visible),
            ..self
        }
    }

    #[must_use]
    pub fn with_color(self, color: &str) -> Self {
        Self {
            color: Some(color.to_owned()),
            ..self
        }
    }
}
