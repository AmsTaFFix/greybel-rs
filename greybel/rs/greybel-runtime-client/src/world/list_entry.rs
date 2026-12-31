use typecast_core::Codec as _;
use typecast_json::Json;

use crate::bindings::world_list::WorldListEntry;

impl WorldListEntry {
    #[must_use]
    pub fn write_json(worlds: &[Self]) -> String {
        String::from_utf8(Json::to_bytes(worlds).expect("a world list encodes"))
            .expect("JSON is UTF-8")
    }
}
