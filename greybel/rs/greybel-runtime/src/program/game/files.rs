use std::collections::HashMap;
use std::rc::Rc;

use greybel_documents::Uri;
use greybel_source_map::SourceMap;

use crate::protocol::SourceLocation;

pub(super) trait GameFile {
    fn to_game_path(&self) -> String;
}

impl GameFile for Uri {
    fn to_game_path(&self) -> String {
        self.slash_fs_path()
    }
}

/// The document of each path Grey Hack knows a program's sources by, such as `/util` for `greybel:util`; other
/// paths are files.
#[derive(Debug, Clone, Default)]
pub(super) struct GameSourceTable {
    uris: Rc<HashMap<String, String>>,
}

impl GameSourceTable {
    pub(super) fn new(source_map: &SourceMap) -> Self {
        let uris = source_map
            .sources()
            .iter()
            .filter_map(|source| Uri::parse(source).ok())
            .map(|uri| (uri.to_game_path(), uri.to_string()))
            .collect();

        Self {
            uris: Rc::new(uris),
        }
    }

    pub(super) fn find_uri(&self, path: &str) -> String {
        self.uris
            .get(path)
            .cloned()
            .unwrap_or_else(|| Uri::file(path).to_string())
    }

    pub(super) fn locate(&self, path: &str, line: i32) -> SourceLocation {
        SourceLocation {
            uri: self.find_uri(path),
            line: u32::try_from(line).unwrap_or(0),
            character: 1,
        }
    }
}
