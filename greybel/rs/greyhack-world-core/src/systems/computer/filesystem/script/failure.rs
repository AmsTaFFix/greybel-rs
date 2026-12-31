use greyhack_behaviour::Refusal;

use crate::FileFailure;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptFileFailure {
    File(FileFailure),
    ExistingEntry(String),
    EmptyPath,
    NoCreatePermission { folder: String, name: String },
    TooManyFolders,
    TooManySubfolders,
    NameConflict,
    RootMove,
    SymlinkToItself,
    Binary(String),
    NoReadPermission(String),
    TooManyPathFolders,
    Refusal(Refusal),
}

impl From<FileFailure> for ScriptFileFailure {
    fn from(failure: FileFailure) -> Self {
        Self::File(failure)
    }
}

impl From<Refusal> for ScriptFileFailure {
    fn from(refusal: Refusal) -> Self {
        Self::Refusal(refusal)
    }
}
