use std::rc::Rc;

use greyhack_behaviour::LibraryKind;
use greyhack_world_modules::Dep;

use crate::storage::nodes::NodeSpec;
use crate::storage::{LibraryIdentityRepository, NodeRepository};
use crate::systems::{
    FileChangeService, FileLookup, FilePermissionService, FileSizeService, LibraryFileService,
    ScriptFileService,
};
use crate::{ComputerId, FileSystemDraft, LibraryId, Node, NodeId, Result};

pub mod changes;
pub mod copy;
pub mod delete;
pub mod libraries;
pub mod lookup;
pub mod permissions;
pub mod script;
pub mod sizes;
pub mod write;

pub struct FileSystemService {
    pub(crate) node_rows: Rc<NodeRepository>,
    pub library_rows: Rc<LibraryIdentityRepository>,
    pub changes: Dep<FileChangeService>,
    pub lookup: Dep<FileLookup>,
    pub permissions: Dep<FilePermissionService>,
    pub sizes: Dep<FileSizeService>,
    pub libraries: Dep<LibraryFileService>,
    pub scripts: Dep<ScriptFileService>,
}

impl FileSystemService {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        node_rows: Rc<NodeRepository>,
        library_rows: Rc<LibraryIdentityRepository>,
    ) -> Self {
        Self {
            node_rows,
            library_rows,
            changes: registry.request(),
            lookup: registry.request(),
            permissions: registry.request(),
            sizes: registry.request(),
            libraries: registry.request(),
            scripts: registry.request(),
        }
    }
}

impl FileSystemService {
    pub async fn find_node_at(&self, computer: ComputerId, path: &str) -> Result<Option<Node>> {
        self.node_rows.find_node_at(computer, path).await
    }

    pub async fn list_children(&self, computer: ComputerId, folder: NodeId) -> Result<Vec<Node>> {
        self.node_rows.list_children(computer, folder).await
    }

    pub async fn insert_node(
        &self,
        computer: ComputerId,
        parent: Option<(NodeId, &str)>,
        name: &str,
        fields: &NodeSpec<'_>,
    ) -> Result<NodeId> {
        self.node_rows
            .insert_node(computer, parent, name, fields)
            .await
    }

    pub async fn remove_node(&self, computer: ComputerId, id: NodeId) -> Result<()> {
        self.node_rows.remove_node(computer, id).await
    }

    pub async fn insert_filesystem_with<L>(
        &self,
        computer: ComputerId,
        draft: &FileSystemDraft<L>,
        library_id: impl AsyncFn(&L) -> Result<LibraryId>,
    ) -> Result<()> {
        self.node_rows
            .insert_filesystem_with(computer, draft, library_id)
            .await
    }

    pub async fn find_library_of(
        &self,
        kind: LibraryKind,
        version: &str,
    ) -> Result<Option<LibraryId>> {
        self.library_rows.find_library_of(kind, version).await
    }

    pub async fn find_latest_library(&self, kind: LibraryKind) -> Result<Option<LibraryId>> {
        self.library_rows.find_latest_library(kind).await
    }

    pub async fn resolve_library_row(&self, kind: LibraryKind, version: &str) -> Result<LibraryId> {
        self.library_rows.resolve_library_row(kind, version).await
    }

    pub async fn find_node_library(&self, node: NodeId) -> Result<Option<LibraryId>> {
        self.node_rows.find_node_library(node).await
    }

    pub async fn set_node_library(&self, node: NodeId, library: Option<LibraryId>) -> Result<()> {
        self.node_rows.set_node_library(node, library).await
    }
}
