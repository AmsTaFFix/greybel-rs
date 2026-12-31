mod types;

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};
use typecast_core::{Codec, ValidatedDecode};
use typecast_json::{Json, JsonReader};
use typedef_core::Validation;
pub use types::{
    CodeRequest, CodeResponse, ErrorResponse, ProjectDocument, SavedWorkspace, Workspace,
};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WorkspaceError {
    #[error(
        "The files have more than {} characters together.",
        Workspace::MAX_CHARACTERS
    )]
    TooLarge,
    #[error("The entry \"{0}\" is not one of the files.")]
    MissingEntry(String),
}

impl Workspace {
    pub const DEFAULT_ENTRY: &str = "main.src";
    pub const MAX_CHARACTERS: usize = 1_200_000;

    pub fn verify_files(&self) -> Result<(), WorkspaceError> {
        if !self.files.contains_key(&self.entry) {
            return Err(WorkspaceError::MissingEntry(self.entry.clone()));
        }

        if self.count_characters() > Self::MAX_CHARACTERS {
            return Err(WorkspaceError::TooLarge);
        }

        Ok(())
    }

    pub fn count_characters(&self) -> usize {
        self.files
            .values()
            .map(|content| content.chars().count())
            .sum()
    }

    pub fn content_hash(&self) -> Vec<u8> {
        let mut hasher = Sha256::new();

        Self::hash_field(&mut hasher, &self.entry);

        for (path, content) in &self.files {
            Self::hash_field(&mut hasher, path);
            Self::hash_field(&mut hasher, content);
        }

        hasher.finalize().to_vec()
    }

    fn hash_field(hasher: &mut Sha256, text: &str) {
        hasher.update((text.len() as u64).to_le_bytes());
        hasher.update(text.as_bytes());
    }
}

/// Legacy `/code` content is plain code for one `main.src`, otherwise a version-1 project document.
pub struct LegacyContent;

impl LegacyContent {
    const MARKER: &str = "project";
    const VERSION: u32 = 1;

    pub fn decode(text: &str) -> Result<Workspace, typecast_json::Error> {
        if Self::is_document(text) {
            return Self::read_document(text, true).map(Self::to_workspace);
        }

        Ok(Self::to_single_file(text))
    }

    pub fn read_legacy(text: &str) -> Workspace {
        match Self::read_document(text, false) {
            Ok(document) if Self::has_project_marker(&document) => Self::to_workspace(document),
            _ => Self::to_single_file(text),
        }
    }

    pub fn encode(workspace: &Workspace) -> String {
        if workspace.entry == Workspace::DEFAULT_ENTRY
            && workspace.files.len() == 1
            && let Some(code) = workspace.files.get(Workspace::DEFAULT_ENTRY)
        {
            return code.clone();
        }

        let document = ProjectDocument {
            entry: workspace.entry.clone(),
            files: workspace.files.clone(),
            greybel: Self::MARKER.to_owned(),
            version: Self::VERSION,
        };

        String::from_utf8(Json::to_bytes(&document).unwrap_or_default()).unwrap_or_default()
    }

    fn is_document(text: &str) -> bool {
        Self::read_document(text, false).is_ok_and(|document| Self::has_project_marker(&document))
    }

    fn has_project_marker(document: &ProjectDocument) -> bool {
        document.greybel == Self::MARKER && document.version == Self::VERSION
    }

    fn read_document(text: &str, validates: bool) -> Result<ProjectDocument, typecast_json::Error> {
        let mut reader = JsonReader::new(text.as_bytes()).with_validation(validates);
        let document = ProjectDocument::decode_with_validation(&mut reader, &Validation::Any)?;

        reader.verify_end()?;

        Ok(document)
    }

    fn to_workspace(document: ProjectDocument) -> Workspace {
        Workspace {
            entry: document.entry,
            files: document.files,
        }
    }

    fn to_single_file(text: &str) -> Workspace {
        Workspace {
            entry: Workspace::DEFAULT_ENTRY.to_owned(),
            files: BTreeMap::from([(Workspace::DEFAULT_ENTRY.to_owned(), text.to_owned())]),
        }
    }
}
