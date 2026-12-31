use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use greybel_interpreter::CodeId;
use greybel_source_map::SourceMap;

pub(super) enum Code {
    Program(greybel_interpreter::Program),
    Entry(CodeId),
}

#[derive(Clone)]
pub(crate) struct CachedCode {
    pub(crate) entry: CodeId,
    pub(crate) source_map: SourceMap,
}

#[derive(Default)]
pub(crate) struct LaunchCache(pub(crate) Rc<RefCell<HashMap<u64, CachedCode>>>);

pub(crate) fn create_launch_key(path: &str, source: &str) -> u64 {
    let mut hasher = DefaultHasher::new();

    (path, source).hash(&mut hasher);

    hasher.finish()
}
