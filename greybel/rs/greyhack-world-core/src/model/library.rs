use greyhack_behaviour::LibraryKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LibraryId(pub u32);

/// Grey Hack `VersionsControl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    pub kind: LibraryKind,
    pub version: String,
}

impl Library {
    #[must_use]
    pub fn name(&self) -> String {
        self.kind.file_name()
    }
}
