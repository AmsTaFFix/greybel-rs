use std::rc::Rc;

use greyhack_world_modules::Dep;

use crate::storage::{LibraryIdentityRepository, NodeRepository};
use crate::systems::FileLookup;
use crate::{ComputerId, Library, LibraryId, Node, Result};

impl LibraryFileService {
    pub async fn find_library_identity(&self, id: LibraryId) -> Result<Option<Library>> {
        self.library_rows.find_library_identity(id).await
    }

    pub async fn find_file_library(
        &self,
        computer: ComputerId,
        path: &str,
        follow: bool,
    ) -> Result<Option<Library>> {
        match self.lookup.find_file(computer, path, follow).await? {
            Some(node) => self.find_library_of(&node).await,
            None => Ok(None),
        }
    }

    /// Grey Hack `VersionsControl.lastLibs`.
    pub async fn find_latest_library(
        &self,
        kind: greyhack_behaviour::LibraryKind,
    ) -> Result<Option<Library>> {
        match self.library_rows.find_latest_library(kind).await? {
            Some(library) => self.library_rows.find_library_identity(library).await,
            None => Ok(None),
        }
    }

    pub async fn find_library_of(&self, node: &Node) -> Result<Option<Library>> {
        match self.node_rows.find_node_library(node.id).await? {
            Some(library) => self.library_rows.find_library_identity(library).await,
            None => Ok(None),
        }
    }

    pub async fn set_library_of(&self, node: &Node, library: Option<&Library>) -> Result<()> {
        let library = match library {
            Some(library) => Some(
                self.library_rows
                    .resolve_library_identity_id(library)
                    .await?,
            ),
            None => None,
        };

        self.node_rows.set_node_library(node.id, library).await
    }
}

pub struct LibraryFileService {
    pub(crate) node_rows: Rc<NodeRepository>,
    pub(crate) library_rows: Rc<LibraryIdentityRepository>,
    pub(crate) lookup: Dep<FileLookup>,
}

impl LibraryFileService {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        node_rows: Rc<NodeRepository>,
        library_rows: Rc<LibraryIdentityRepository>,
    ) -> Self {
        Self {
            node_rows,
            library_rows,
            lookup: registry.request(),
        }
    }
}
