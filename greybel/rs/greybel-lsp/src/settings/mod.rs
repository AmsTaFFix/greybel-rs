mod options;
mod types;

use serde_json::Value;
use typecast_core::ValidatedDecode;
use typecast_json::JsonReader;
use typedef_core::Validation;
pub use types::{
    Dialect, FeatureSwitches, InitializationOptions, InlayHintSwitches, LanguageServerSettings,
};

impl LanguageServerSettings {
    pub const SECTION: &str = "greybel";

    /// Skips entries with unknown keys, such as settings or diagnostic codes of a newer version. Reads `null` and `[]`
    /// as `{}`.
    pub fn read(value: &Value) -> Result<Self, typecast_json::Error> {
        let text = if is_unset(value) {
            "{}".to_owned()
        } else {
            value.to_string()
        };
        let mut reader = JsonReader::new(text.as_bytes())
            .with_validation(true)
            .with_unknown_record_key_skip(true);
        let mut settings = Self::decode_with_validation(&mut reader, &Validation::Any)?;

        reader.verify_end()?;
        settings.source.normalize();

        Ok(settings)
    }
}

impl InitializationOptions {
    /// A missing value, `null` and `[]` select the defaults.
    pub fn read(value: Option<&Value>) -> Result<Self, typecast_json::Error> {
        let text = match value {
            Some(value) if !is_unset(value) => value.to_string(),
            _ => return Ok(Self::default()),
        };
        let mut reader = JsonReader::new(text.as_bytes()).with_validation(true);
        let options = Self::decode_with_validation(&mut reader, &Validation::Any)?;

        reader.verify_end()?;

        Ok(options)
    }

    #[must_use]
    pub const fn to_dialect(&self) -> greybel_core::Dialect {
        match self.dialect {
            Dialect::MiniScript => greybel_core::Dialect::MiniScript,
            Dialect::Greybel => greybel_core::Dialect::Greybel,
            Dialect::GreyScript => greybel_core::Dialect::GreyScript,
        }
    }
}

/// Neovim sends an empty Lua table as `[]`.
fn is_unset(value: &Value) -> bool {
    value.is_null() || value.as_array().is_some_and(Vec::is_empty)
}
