mod types;

use typecast_core::{Codec, Decode};
use typecast_json::{Json, JsonReader};
pub use types::LineMap;

use crate::{Mapping, SourceMap};

impl LineMap {
    #[must_use]
    pub fn from_source_map(map: &SourceMap) -> Self {
        Self {
            sources: map.sources().to_vec(),
            mappings: map
                .mappings()
                .iter()
                .map(|mapping| vec![mapping.first, mapping.last, mapping.source, mapping.line])
                .collect(),
        }
    }

    pub fn read(text: &str) -> Result<Self, typecast_json::Error> {
        let mut reader = JsonReader::new(text.as_bytes());
        let map = Self::decode(&mut reader)?;

        reader.verify_end()?;

        Ok(map)
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        String::from_utf8(Json::to_bytes(self).expect("a line map encodes")).expect("JSON is UTF-8")
    }

    #[must_use]
    pub fn to_source_map(&self) -> SourceMap {
        let mappings = self
            .mappings
            .iter()
            .filter_map(|mapping| match mapping.as_slice() {
                &[first, last, source, line] => Some(Mapping::new(first, last, source, line)),
                _ => None,
            })
            .collect();

        SourceMap::new(self.sources.clone(), mappings)
    }
}
