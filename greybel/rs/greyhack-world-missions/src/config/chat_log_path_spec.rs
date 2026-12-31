use serde::Deserialize;

use super::defaults::default_true;

/// `MissionConfig.ChatLogPathSpec`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatLogPathSpec {
    pub random_path: bool,
    pub path: String,
}

impl Default for ChatLogPathSpec {
    fn default() -> Self {
        Self {
            random_path: default_true(),
            path: String::new(),
        }
    }
}
