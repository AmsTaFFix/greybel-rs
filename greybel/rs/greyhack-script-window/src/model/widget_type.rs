use serde::{Deserialize, Serialize};

/// `ScriptGui.GuiWidgetType`, the index into `ScriptWindow.widgetPrefabs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(try_from = "i32", into = "i32")]
pub enum GuiWidgetType {
    #[default]
    Label,
    Button,
    Input,
    Password,
    Checkbox,
    Dropdown,
    List,
    Progress,
    Row,
    Column,
    TextArea,
}

impl GuiWidgetType {
    pub const ALL: [Self; 11] = [
        Self::Label,
        Self::Button,
        Self::Input,
        Self::Password,
        Self::Checkbox,
        Self::Dropdown,
        Self::List,
        Self::Progress,
        Self::Row,
        Self::Column,
        Self::TextArea,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Label => "label",
            Self::Button => "button",
            Self::Input => "input",
            Self::Password => "password",
            Self::Checkbox => "checkbox",
            Self::Dropdown => "dropdown",
            Self::List => "list",
            Self::Progress => "progress",
            Self::Row => "row",
            Self::Column => "column",
            Self::TextArea => "textarea",
        }
    }

    #[must_use]
    pub const fn is_container(self) -> bool {
        matches!(self, Self::Row | Self::Column)
    }

    /// The prefab's `ScriptWidget.input`: a `TMP_InputField`.
    #[must_use]
    pub const fn has_input(self) -> bool {
        matches!(self, Self::Input | Self::Password | Self::TextArea)
    }

    /// The prefab's `ScriptWidget.label`: the text `set_text` writes.
    #[must_use]
    pub const fn has_label(self) -> bool {
        matches!(self, Self::Label | Self::Button | Self::Checkbox)
    }

    /// The prefab's `ScriptWidget.focus`: the `Selectable` `LinkFocus` links.
    #[must_use]
    pub const fn has_focus(self) -> bool {
        matches!(
            self,
            Self::Button
                | Self::Input
                | Self::Password
                | Self::TextArea
                | Self::Checkbox
                | Self::Dropdown
        )
    }

    /// The prefab's `ScriptWidget.group`: the `CanvasGroup` `set_enabled` sets.
    #[must_use]
    pub const fn has_group(self) -> bool {
        !matches!(
            self,
            Self::Label | Self::Progress | Self::Row | Self::Column
        )
    }

    /// The widgets whose `ScriptWidget.GetValue` isn't null.
    #[must_use]
    pub const fn has_value(self) -> bool {
        matches!(
            self,
            Self::Input
                | Self::Password
                | Self::TextArea
                | Self::Checkbox
                | Self::Dropdown
                | Self::List
        )
    }
}

impl TryFrom<i32> for GuiWidgetType {
    type Error = String;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        usize::try_from(value)
            .ok()
            .and_then(|index| Self::ALL.get(index).copied())
            .ok_or_else(|| format!("{value} is no GuiWidgetType"))
    }
}

impl From<GuiWidgetType> for i32 {
    fn from(value: GuiWidgetType) -> Self {
        value as Self
    }
}
