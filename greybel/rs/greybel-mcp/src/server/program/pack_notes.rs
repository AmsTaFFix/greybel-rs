use std::cell::RefCell;
use std::collections::BTreeMap;

use greybel_runtime::protocol::PackModuleDifference;

#[derive(Default)]
pub struct PackNoteLog(RefCell<BTreeMap<String, u64>>);

impl PackNoteLog {
    pub fn insert(&self, module: &PackModuleDifference) -> bool {
        self.0
            .borrow_mut()
            .insert(module.path.clone(), module.content_hash)
            != Some(module.content_hash)
    }
}
