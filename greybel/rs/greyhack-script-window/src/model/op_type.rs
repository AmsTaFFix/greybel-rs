use serde::{Deserialize, Serialize};

/// `ScriptGui.GuiOpType`; Newtonsoft writes it as its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(try_from = "i32", into = "i32")]
pub enum GuiOpType {
    #[default]
    CreateWindow,
    AddWidget,
    SetWidget,
    ShowWindow,
    CloseWindow,
    RemoveWidget,
}

impl GuiOpType {
    const ALL: [Self; 6] = [
        Self::CreateWindow,
        Self::AddWidget,
        Self::SetWidget,
        Self::ShowWindow,
        Self::CloseWindow,
        Self::RemoveWidget,
    ];
}

impl TryFrom<i32> for GuiOpType {
    type Error = String;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        usize::try_from(value)
            .ok()
            .and_then(|index| Self::ALL.get(index).copied())
            .ok_or_else(|| format!("{value} is no GuiOpType"))
    }
}

impl From<GuiOpType> for i32 {
    fn from(value: GuiOpType) -> Self {
        value as Self
    }
}
