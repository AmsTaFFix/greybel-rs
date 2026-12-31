mod types;

use typecast_core::{Codec, Decode};
use typecast_json::{Json, JsonReader};
pub use types::UpdateCheckRecord;

impl UpdateCheckRecord {
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let mut reader = JsonReader::new(text.as_bytes());
        let record = Self::decode(&mut reader).ok()?;

        reader.verify_end().ok()?;

        Some(record)
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        String::from_utf8(Json::to_bytes(self).expect("an update check record encodes"))
            .expect("JSON is UTF-8")
    }
}

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
