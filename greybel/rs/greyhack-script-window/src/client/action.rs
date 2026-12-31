use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowAction {
    /// Types into text fields; no event.
    Set {
        values: Vec<(String, String)>,
    },
    Click {
        id: String,
    },
    /// Sets a checkbox, dropdown or list (a checkbox toggles without a value), which sends `change`.
    Change {
        id: String,
        value: Option<String>,
    },
    /// Optionally types the value, then submits an input or password field.
    Submit {
        id: String,
        value: Option<String>,
    },
    Close,
}
