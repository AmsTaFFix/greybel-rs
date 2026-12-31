use std::rc::Rc;

use greyhack_behaviour::PermissionSet;
use greyhack_world_modules::Dep;

use crate::storage::nodes::NodeSpec;
use crate::storage::{ComputerRepository, LibraryIdentityRepository, NodeRepository};
use crate::systems::{
    FileLookup, FilePermissionService, FileSizeService, LibraryFileService, UserService,
};
use crate::{LibraryId, Node, NodeDraft, Result, WorldRef};

impl FileChangeService {
    pub async fn add_node(&self, folder: &Node, node: &NodeDraft) -> Result<Node> {
        let db = self.library_rows.clone();

        self.add_node_with(folder, node, async move |library| {
            db.resolve_library_identity_id(library).await
        })
        .await
    }

    pub async fn add_node_with<L>(
        &self,
        folder: &Node,
        node: &NodeDraft<L>,
        library_id: impl AsyncFn(&L) -> Result<LibraryId>,
    ) -> Result<Node>
    where
        L: Clone,
    {
        if let Some(same_name) = self.lookup.find_child(folder, &node.name).await? {
            self.node_rows
                .remove_node(folder.computer, same_name.id)
                .await?;
        }

        let mut node = node.clone();

        // Player-created nodes use the world clock (`PlayerUtils.CrearArchivo`).
        node.timestamp = self.world.time_seconds();

        let id = self
            .node_rows
            .insert_node(
                folder.computer,
                Some((folder.id, &folder.path)),
                &node.name,
                &NodeSpec::from_draft(&node),
            )
            .await?;
        let new_node = self
            .node_rows
            .find_node(folder.computer, id)
            .await?
            .expect("the node just inserted");

        if let Some(library) = node.library() {
            let library = library_id(library).await?;

            self.node_rows
                .set_node_library(new_node.id, Some(library))
                .await?;
        }

        Ok(new_node)
    }

    pub async fn save_node(&self, node: &Node) -> Result<()> {
        self.node_rows.save_node(node).await
    }

    /// No owner or protection check (`Fichero.SetPermisos`).
    pub async fn set_permissions(&self, nodes: &[&Node], permissions: PermissionSet) -> Result<()> {
        for node in nodes {
            let mut node = (*node).clone();

            node.permissions = permissions;
            self.node_rows.save_node(&node).await?;
        }

        Ok(())
    }

    pub async fn remove_node(&self, node: &Node) -> Result<bool> {
        if node.parent.is_none() {
            return Ok(false);
        }

        self.node_rows.remove_node(node.computer, node.id).await?;

        Ok(true)
    }

    /// Copy-then-delete creates new rows.
    pub async fn move_node(&self, node: &Node, folder: &Node, name: &str) -> Result<Node> {
        let copy = self.copy_node(node, folder, name).await?;

        if self
            .node_rows
            .find_node(node.computer, node.id)
            .await?
            .is_some()
        {
            self.node_rows.remove_node(node.computer, node.id).await?;
        }

        Ok(copy)
    }
}

pub struct FileChangeService {
    pub(crate) world: WorldRef,
    pub(crate) node_rows: Rc<NodeRepository>,
    pub(crate) library_rows: Rc<LibraryIdentityRepository>,
    pub(crate) lookup: Dep<FileLookup>,
    pub(crate) permissions: Dep<FilePermissionService>,
    pub(crate) sizes: Dep<FileSizeService>,
    pub(crate) library_files: Dep<LibraryFileService>,
    pub(crate) computer_rows: Rc<ComputerRepository>,
    pub(crate) users: Dep<UserService>,
}

impl FileChangeService {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        node_rows: Rc<NodeRepository>,
        library_rows: Rc<LibraryIdentityRepository>,
        computer_rows: Rc<ComputerRepository>,
    ) -> Self {
        Self {
            world: registry.world::<WorldRef>().clone(),
            node_rows,
            library_rows,
            lookup: registry.request(),
            permissions: registry.request(),
            sizes: registry.request(),
            library_files: registry.request(),
            computer_rows,
            users: registry.request(),
        }
    }
}
