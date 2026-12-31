mod types;

use typecast_core::{Codec, ValidatedDecode};
use typecast_json::{Json, JsonReader};
use typedef_core::Validation;
pub use types::{ToolchainIndex, ToolchainRecord};

impl ToolchainIndex {
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let mut reader = JsonReader::new(text.as_bytes()).with_validation(true);
        let index = Self::decode_with_validation(&mut reader, &Validation::Any).ok()?;

        reader.verify_end().ok()?;

        Some(index)
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        String::from_utf8(Json::to_bytes(self).expect("a toolchain index encodes"))
            .expect("JSON is UTF-8")
    }
}
