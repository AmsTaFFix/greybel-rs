mod asset_record;
mod reference;

pub use asset_record::{AssetRecord, RecordedRect, fingerprints_of_records, read_fingerprints};
pub use reference::{Capture, Reference, ReferenceError};
