use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};

/// `ScriptGui.GuiEventType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "i32", into = "i32")]
pub enum GuiEventType {
    Click,
    Close,
    Submit,
    Change,
}

/// What `ScriptWindow.SendToScript` sends: the window, the widget (none for `Close`), the type and every widget value
/// that isn't null, in the order of the window's `Dictionary<string, ScriptWidget>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GuiEvent {
    pub window: i32,
    pub id: Option<String>,
    #[serde(rename = "type")]
    pub kind: GuiEventType,
    #[serde(serialize_with = "GuiEvent::serialize_values")]
    pub values: Vec<(String, String)>,
}

impl GuiEventType {
    const ALL: [Self; 4] = [Self::Click, Self::Close, Self::Submit, Self::Change];

    /// The `type` string `wait_event` returns.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Click => "click",
            Self::Close => "close",
            Self::Submit => "submit",
            Self::Change => "change",
        }
    }
}

impl TryFrom<i32> for GuiEventType {
    type Error = String;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        usize::try_from(value)
            .ok()
            .and_then(|index| Self::ALL.get(index).copied())
            .ok_or_else(|| format!("{value} is no GuiEventType"))
    }
}

impl From<GuiEventType> for i32 {
    fn from(value: GuiEventType) -> Self {
        value as Self
    }
}

impl GuiEvent {
    #[must_use]
    pub fn find_value(&self, id: &str) -> Option<&str> {
        self.values
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, value)| value.as_str())
    }

    fn serialize_values<S: Serializer>(
        values: &[(String, String)],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(values.len()))?;

        for (key, value) in values {
            map.serialize_entry(key, value)?;
        }

        map.end()
    }
}
