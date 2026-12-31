use std::rc::Rc;

use greyhack_world_modules::Dep;

use crate::storage::NodeRepository;
use crate::systems::{FileLookup, UserService};
use crate::{ComputerId, FileFailure, Node, Result, User};

/// Shared by both permission callers.
pub(crate) async fn can_access(
    node: &Node,
    user: Option<&User>,
    lookup: &FileLookup,
) -> Result<bool> {
    let Some(user) = user else {
        return Ok(false);
    };
    let mut parent = node.parent;

    while let Some(id) = parent {
        let Some(folder) = lookup.find_node(node.computer, id).await? else {
            return Ok(false);
        };

        if !folder.can_execute(Some(user)) {
            return Ok(false);
        }

        parent = folder.parent;
    }

    Ok(true)
}

impl FilePermissionService {
    /// Grey Hack `Fichero.TienePermisoAcceso`.
    pub async fn can_access(&self, node: &Node, user: Option<&User>) -> Result<bool> {
        can_access(node, user, &self.lookup).await
    }

    pub async fn has_node_permission(
        &self,
        node: &Node,
        permission: greyhack_behaviour::Permission,
        user: Option<&User>,
    ) -> Result<bool> {
        if !self.can_access(node, user).await? {
            return Ok(false);
        }

        Ok(match permission {
            greyhack_behaviour::Permission::Read => node.can_read(user),
            greyhack_behaviour::Permission::Write => node.can_write(user),
            greyhack_behaviour::Permission::Execute => node.can_execute(user),
        })
    }

    pub async fn has_user_permission(
        &self,
        computer: ComputerId,
        user: &str,
        node: &Node,
        permission: greyhack_behaviour::Permission,
    ) -> Result<bool> {
        let user = self.users.find_user(computer, user).await?;

        self.has_node_permission(node, permission, user.as_ref())
            .await
    }

    /// Grey Hack `Carpeta.PuedeModificarContenido`.
    pub async fn can_modify_contents(&self, folder: &Node, user: Option<&User>) -> Result<bool> {
        Ok(self
            .has_node_permission(folder, greyhack_behaviour::Permission::Write, user)
            .await?
            && self
                .has_node_permission(folder, greyhack_behaviour::Permission::Execute, user)
                .await?)
    }

    /// Grey Hack `UpdatePermisos`.
    pub async fn change_permissions(
        &self,
        node: &Node,
        change: &str,
        user: Option<&User>,
        recursive: bool,
    ) -> Result<Result<(), FileFailure>> {
        let Some(permissions) = node.permissions.with_change(change) else {
            return Ok(Err(FileFailure::WrongFormat));
        };

        if !self.can_access(node, user).await? {
            return Ok(Err(FileFailure::NoPermission));
        }

        let mut copy = node.clone();

        if let Err(failure) = copy.try_set_permissions(permissions, user) {
            return Ok(Err(failure));
        }

        self.node_rows.save_node(&copy).await?;

        if recursive {
            for mut below in self
                .node_rows
                .list_tree_below(node.computer, &node.path)
                .await?
            {
                let Some(permissions) = below.permissions.with_change(change) else {
                    continue;
                };

                if self.can_access(&below, user).await?
                    && below.try_set_permissions(permissions, user).is_ok()
                {
                    self.node_rows.save_node(&below).await?;
                }
            }
        }

        Ok(Ok(()))
    }

    /// Grey Hack `SetOwner` / `SetGrupo`.
    pub async fn set_owner(
        &self,
        node: &Node,
        owner: Option<&str>,
        group: Option<&str>,
        user: Option<&User>,
        recursive: bool,
    ) -> Result<Result<(), FileFailure>> {
        let mut nodes = vec![node.clone()];

        if recursive {
            nodes.extend(
                self.node_rows
                    .list_tree_below(node.computer, &node.path)
                    .await?,
            );
        }

        for (index, mut node) in nodes.into_iter().enumerate() {
            let permissible = self.can_access(&node, user).await?
                && user.is_some_and(|user| {
                    (user.is_root() || user.name == node.owner)
                        && !node.is_protected
                        && owner.is_none_or(|owner| user.is_root() || owner == node.owner)
                        && group.is_none_or(|group| {
                            user.is_root()
                                || group == node.group
                                || user.groups.iter().any(|candidate| candidate == group)
                        })
                });

            if !permissible {
                if index == 0 {
                    return Ok(Err(FileFailure::NoPermission));
                }

                continue;
            }

            if let Some(owner) = owner {
                owner.clone_into(&mut node.owner);
            }

            if let Some(group) = group {
                group.clone_into(&mut node.group);
            }

            self.node_rows.save_node(&node).await?;
        }

        Ok(Ok(()))
    }
}

pub struct FilePermissionService {
    pub(crate) node_rows: Rc<NodeRepository>,
    pub(crate) users: Dep<UserService>,
    pub(crate) lookup: Dep<FileLookup>,
}

impl FilePermissionService {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        node_rows: Rc<NodeRepository>,
    ) -> Self {
        Self {
            node_rows,
            users: registry.request(),
            lookup: registry.request(),
        }
    }
}
