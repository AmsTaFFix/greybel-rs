use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct PublicService {
    #[serde(rename = "ID")]
    pub service: u8,
    #[serde(rename = "probabilidad")]
    pub chance: u8,
    #[serde(rename = "isClosed")]
    pub is_closed: bool,
}

static PUBLIC_SERVICES: LazyLock<BTreeMap<String, Vec<PublicService>>> = LazyLock::new(|| {
    serde_json::from_str(crate::bundle::text("config/public_services.json"))
        .expect("the game's public service table is valid JSON")
});

#[must_use]
pub fn public_services(kind: &str) -> &'static [PublicService] {
    PUBLIC_SERVICES.get(kind).map_or(&[], Vec::as_slice)
}
