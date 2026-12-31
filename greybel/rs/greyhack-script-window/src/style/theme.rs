use serde::Deserialize;

/// What a theme key colours: a property of a component of the window or of a widget prefab, under a condition.
#[derive(Debug, Clone, Deserialize)]
pub struct ThemeTarget {
    pub key: String,
    pub prefab: String,
    pub path: String,
    pub component: String,
    pub property: String,
    pub condition: ThemeCondition,
    pub alpha: Option<f32>,
}

/// When a theme target applies: always; for the window of a local or remote terminal; for the active user or root;
/// for a widget without or with the `IgnoreTheme` tag that `set_color` gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeCondition {
    Always,
    Local,
    Remote,
    User,
    Root,
    #[serde(rename = "themed")]
    Standard,
    Custom,
}
