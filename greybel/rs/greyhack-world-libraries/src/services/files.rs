use greyhack_behaviour::LibraryKind;
use greyhack_world_core::{
    ComputerId, LibraryId, LibraryVersionService, NetworkId, Node, Result, WorldRef,
};
use greyhack_world_effects::BoxFuture;

use crate::Library;

impl LibraryFileService {
    pub async fn full_file_library(
        &self,
        computer: ComputerId,
        path: &str,
        follow: bool,
    ) -> Result<Option<Library>> {
        match self.files.lookup.find_file(computer, path, follow).await? {
            Some(node) => self.full_library_of(&node).await,
            None => Ok(None),
        }
    }

    pub async fn latest_full_library(&self, kind: LibraryKind) -> Result<Option<Library>> {
        match self.files.find_latest_library(kind).await? {
            Some(library) => self.libraries.library(library).await,
            None => Ok(None),
        }
    }

    pub async fn full_library_of(&self, node: &Node) -> Result<Option<Library>> {
        match self.files.find_node_library(node.id).await? {
            Some(library) => self.libraries.library(library).await,
            None => Ok(None),
        }
    }

    pub async fn set_full_library_version(
        &self,
        computer: ComputerId,
        path: &str,
        version: &str,
    ) -> Result<bool> {
        let Some(node) = self.files.lookup.find_file(computer, path, false).await? else {
            return Ok(false);
        };
        let Some(mut library) = self.full_library_of(&node).await? else {
            return Ok(false);
        };

        library.version = version.to_owned();
        self.set_full_library_of(&node, Some(&library)).await?;

        Ok(true)
    }

    pub async fn add_full_node(&self, folder: &Node, node: &crate::NodeDraft) -> Result<Node> {
        let libraries = self.libraries.clone();

        self.files
            .changes
            .add_node_with(folder, node, async move |library| {
                libraries.find_or_create_library_id(library).await
            })
            .await
    }

    pub async fn set_full_library_of(&self, node: &Node, library: Option<&Library>) -> Result<()> {
        let library = match library {
            Some(library) => {
                let id = self.libraries.find_or_create_library_id(library).await?;

                self.files
                    .resolve_library_row(library.kind, &library.version)
                    .await?;

                Some(id)
            }
            None => None,
        };

        self.files.set_node_library(node.id, library).await
    }
}

pub struct LibraryFileService {
    pub(crate) libraries: std::rc::Rc<crate::storage::LibraryRepository>,
    pub(crate) files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
}

impl LibraryFileService {
    pub(crate) fn new(
        libraries: std::rc::Rc<crate::storage::LibraryRepository>,
        files: greyhack_world_modules::Dep<greyhack_world_core::FileSystemService>,
    ) -> Self {
        Self { libraries, files }
    }
}

impl LibraryFileService {
    pub async fn find_or_create_library_id(&self, library: &Library) -> Result<LibraryId> {
        self.libraries.find_or_create_library_id(library).await
    }
}

impl LibraryVersionService for LibraryFileService {
    fn set_library_version<'a>(
        &'a self,
        _: &'a WorldRef,
        computer: ComputerId,
        path: &'a str,
        version: &'a str,
    ) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move { self.set_full_library_version(computer, path, version).await })
    }

    fn find_network_library(
        &self,
        network: NetworkId,
        kind: LibraryKind,
    ) -> BoxFuture<'_, Result<Option<LibraryId>>> {
        Box::pin(async move {
            Ok(self
                .libraries
                .network_library_choices(network)
                .await?
                .into_iter()
                .find_map(|(choice, library)| (choice == kind).then_some(library)))
        })
    }
}
