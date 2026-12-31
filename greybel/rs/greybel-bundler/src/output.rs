use greybel_documents::Uri;
use greybel_source_map::SourceMap;

use crate::destination::Destination;
use crate::game_text::{CharacterCount, GameText};
use crate::options::AutoCompile;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFile {
    pub source: Uri,
    pub path: String,
    pub code: String,
    pub source_map: SourceMap,
}

impl OutputFile {
    #[must_use]
    pub fn size_violation(&self) -> Option<String> {
        let length = GameText(&self.code).len();

        (length > BuildOutput::GAME_FILE_LIMIT).then(|| {
            format!(
                "{} has {} characters; Grey Hack saves at most {} per file.",
                self.path,
                CharacterCount(length),
                CharacterCount(BuildOutput::GAME_FILE_LIMIT)
            )
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildOutput {
    pub root: Uri,
    pub files: Vec<OutputFile>,
    pub entries: Vec<String>,
    pub destination: Destination,
    pub auto_compile: Option<AutoCompile>,
    pub split_parts: usize,
}

impl BuildOutput {
    /// Grey Hack's `OS.MAX_CHARS_FILE`, in UTF-16 units.
    pub const GAME_FILE_LIMIT: usize = 160_000;
    pub const GAME_IMPORT_LIMIT: usize = 4_000_000;

    #[must_use]
    pub fn file(&self, path: &str) -> Option<&OutputFile> {
        self.files.iter().find(|file| file.path == path)
    }

    #[must_use]
    pub fn upload_directory(&self) -> &str {
        if self.auto_compile.is_some() {
            &self.destination.resources
        } else {
            &self.destination.directory
        }
    }

    pub(crate) fn ingame_path(&self, file: &OutputFile) -> String {
        format!("{}/{}", self.upload_directory(), file.path)
    }
}
