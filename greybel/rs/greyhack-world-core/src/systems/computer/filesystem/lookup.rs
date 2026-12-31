use std::rc::Rc;

use greyhack_behaviour::MAX_SYMLINKS;
use greyhack_behaviour::path::{self, normalize};
use greyhack_world_modules::Dep;

use crate::storage::NodeRepository;
use crate::systems::{FileLookup as FileLookupService, UserService};
use crate::{ComputerId, Node, NodeId, Result};

impl FileLookupService {
    pub async fn find_node(&self, computer: ComputerId, id: NodeId) -> Result<Option<Node>> {
        self.node_rows.find_node(computer, id).await
    }

    pub async fn find_root(&self, computer: ComputerId) -> Result<Option<Node>> {
        self.node_rows.find_root(computer).await
    }

    /// Grey Hack `GetCarpeta`.
    pub async fn find_folder(
        &self,
        computer: ComputerId,
        path: &str,
        follow: bool,
    ) -> Result<Option<Node>> {
        if path.is_empty() {
            return Ok(None);
        }

        let mut path = path.to_owned();
        let mut follow = follow;

        for links in 0.. {
            let clean_path = normalize(&path);
            let Some(node) = self
                .node_rows
                .find_node_at(computer, clean_path.as_ref())
                .await?
                .filter(Node::is_folder)
            else {
                return Ok(None);
            };

            if !follow || !node.is_symlink() {
                return Ok(Some(node));
            }

            if node.symlink == node.path || links > MAX_SYMLINKS {
                return Ok(None);
            }

            if Box::pin(self.find_folder(computer, &node.symlink, false))
                .await?
                .is_none()
            {
                return Ok(Some(node));
            }

            path.clone_from(&node.symlink);
            follow = true;
        }

        Ok(None)
    }

    /// Grey Hack `GetArchivo`.
    pub async fn find_file(
        &self,
        computer: ComputerId,
        path: &str,
        follow: bool,
    ) -> Result<Option<Node>> {
        if path.is_empty() {
            return Ok(None);
        }

        let mut path = normalize(path).into_owned();
        let mut follow = follow;

        for links in 0.. {
            // A direct match proves no parent symlink; traverse parents only after a miss.
            let node = match self.node_rows.find_node_at(computer, &path).await? {
                Some(node) if !node.is_folder() => Some(node),
                Some(_) => None,
                None => {
                    let Some(folder) = self
                        .find_folder(computer, path::parent(&path), true)
                        .await?
                    else {
                        return Ok(None);
                    };

                    self.node_rows
                        .find_node_at(computer, &path::join(&folder.path, path::file_name(&path)))
                        .await?
                        .filter(|node| !node.is_folder())
                }
            };
            let Some(node) = node else {
                return Ok(None);
            };

            if !follow || !node.is_symlink() {
                return Ok(Some(node));
            }

            if node.symlink == node.path || links > MAX_SYMLINKS {
                return Ok(None);
            }

            if Box::pin(self.find_file(computer, &node.symlink, false))
                .await?
                .is_none()
            {
                return Ok(Some(node));
            }

            path.clone_from(&node.symlink);
            follow = true;
        }

        Ok(None)
    }

    /// Grey Hack `GetFichero`.
    pub async fn find_entry(
        &self,
        computer: ComputerId,
        path: &str,
        follow: bool,
    ) -> Result<Option<Node>> {
        match self.find_file(computer, path, follow).await? {
            Some(file) => Ok(Some(file)),
            None => self.find_folder(computer, path, follow).await,
        }
    }

    /// Grey Hack `HelperScript.HelperValFile.GetAccessibleFile`.
    pub async fn find_entry_for_user(
        &self,
        computer: ComputerId,
        path: &str,
        follow: bool,
        user: &str,
    ) -> Result<Option<Node>> {
        let Some(account) = self.users.find_user(computer, user).await? else {
            return Ok(None);
        };
        let Some(node) = self.find_entry(computer, path, follow).await? else {
            return Ok(None);
        };

        Ok(
            crate::systems::computer::filesystem::permissions::can_access(
                &node,
                Some(&account),
                self,
            )
            .await?
            .then_some(node),
        )
    }

    pub async fn read_content(
        &self,
        computer: ComputerId,
        path: &str,
        follow: bool,
    ) -> Result<Option<String>> {
        Ok(self
            .find_file(computer, path, follow)
            .await?
            .and_then(|node| node.data().map(|data| data.content.clone())))
    }

    /// Grey Hack `GetFicheros`.
    pub async fn list_children(&self, folder: &Node) -> Result<Vec<Node>> {
        self.node_rows
            .list_children(folder.computer, folder.id)
            .await
    }

    pub async fn list_folders(&self, folder: &Node) -> Result<Vec<Node>> {
        let mut children = self.list_children(folder).await?;

        children.retain(Node::is_folder);

        Ok(children)
    }

    pub async fn list_files(&self, folder: &Node) -> Result<Vec<Node>> {
        let mut children = self.list_children(folder).await?;

        children.retain(|node| !node.is_folder());

        Ok(children)
    }

    pub async fn find_child(&self, folder: &Node, name: &str) -> Result<Option<Node>> {
        self.node_rows
            .find_node_at(folder.computer, &path::join(&folder.path, name))
            .await
    }
}

pub struct FileLookup {
    pub(crate) node_rows: Rc<NodeRepository>,
    pub(crate) users: Dep<UserService>,
}

impl FileLookup {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        node_rows: Rc<NodeRepository>,
    ) -> Self {
        Self {
            node_rows,
            users: registry.request(),
        }
    }
}
