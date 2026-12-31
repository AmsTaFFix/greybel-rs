use serde::{Deserialize, Deserializer};

/// Deserializes an optional text field so that an empty or whitespace-only string counts as absent, as MCP clients and
/// models often send `""` for optional fields they don't use.
pub(crate) struct OptionalText;

impl OptionalText {
    /// For `#[serde(default, deserialize_with = "OptionalText::deserialize")]` on an `Option<String>` field.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<String>, D::Error> {
        let text = Option::<String>::deserialize(deserializer)?;

        Ok(text.filter(|text| !text.trim().is_empty()))
    }
}
