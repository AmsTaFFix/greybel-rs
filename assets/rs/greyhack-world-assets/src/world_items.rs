use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WorldItem {
    #[serde(rename = "ID")]
    pub id: String,
    pub name: String,
    #[serde(rename = "onlyFile")]
    pub only_file: bool,
    #[serde(rename = "onlyMail")]
    pub only_mail: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WorldItemTable {
    #[serde(rename = "itemImages")]
    pub images: Vec<WorldItem>,
    #[serde(rename = "itemTexts")]
    pub texts: Vec<WorldItem>,
    #[serde(rename = "itemTextsNB")]
    pub neurobox_texts: Vec<WorldItem>,
}

impl WorldItemTable {
    #[must_use]
    pub fn load() -> &'static Self {
        static ITEMS: LazyLock<WorldItemTable> = LazyLock::new(|| {
            serde_json::from_str(
                crate::bundle::text("config/world_items.json").trim_start_matches('\u{feff}'),
            )
            .expect("the bundled world items are valid")
        });

        &ITEMS
    }
}
