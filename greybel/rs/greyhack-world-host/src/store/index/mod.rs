mod types;

use typecast_core::{Codec, Decode};
use typecast_json::{Json, JsonReader};
pub(crate) use types::{SavedWorld, WorldFormat, WorldIndex};

impl WorldIndex {
    /// Fields of newer versions are skipped.
    pub(crate) fn read(text: &str) -> Result<Self, typecast_json::Error> {
        let mut reader = JsonReader::new(text.as_bytes());
        let index = Self::decode(&mut reader)?;

        reader.verify_end()?;

        Ok(index)
    }

    pub(crate) fn to_json(&self) -> String {
        String::from_utf8(Json::to_bytes(self).expect("a world index encodes"))
            .expect("JSON is UTF-8")
    }
}
