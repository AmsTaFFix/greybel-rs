use greyhack_behaviour::{FileData, Permission, check_content};

use super::failure::ScriptFileFailure;
use crate::systems::ScriptFileService;
use crate::{FileFailure, Node, Result};

impl ScriptFileService {
    /// Grey Hack `FileIntrinsics.get_folders` / `get_files`.
    pub async fn list_entries(
        &self,
        node: &Node,
        user: &str,
        path: &str,
        folders: bool,
    ) -> Result<Result<Vec<Node>, FileFailure>> {
        let account = self.users.find_user(node.computer, user).await?;

        if !self
            .permissions
            .has_node_permission(node, Permission::Read, account.as_ref())
            .await?
        {
            return Ok(Err(FileFailure::FolderReadPermission(path.to_owned())));
        }

        Ok(Ok(if folders {
            self.lookup.list_folders(node).await?
        } else {
            self.lookup.list_files(node).await?
        }))
    }

    /// Grey Hack `FileIntrinsics.get_content`.
    pub async fn read_content(
        &self,
        node: &Node,
        user: &str,
        path: &str,
    ) -> Result<Result<String, ScriptFileFailure>> {
        let Some(data) = node.data().filter(|data| !data.is_binary()) else {
            return Ok(Err(ScriptFileFailure::Binary(path.to_owned())));
        };
        let account = self.users.find_user(node.computer, user).await?;

        if !node.can_read(account.as_ref()) {
            return Ok(Err(ScriptFileFailure::NoReadPermission(path.to_owned())));
        }

        Ok(Ok(data.content.clone()))
    }

    /// Grey Hack `FileIntrinsics.set_content`.
    pub async fn write_content(
        &self,
        node: &Node,
        user: &str,
        path: &str,
        content: &str,
    ) -> Result<Result<bool, ScriptFileFailure>> {
        let mut node = node.clone();

        if let Err(refusal) = check_content(content) {
            return Ok(Err(refusal.into()));
        }

        if node.data().is_none_or(FileData::is_binary) {
            return Ok(Err(ScriptFileFailure::Binary(path.to_owned())));
        }

        let account = self.users.find_user(node.computer, user).await?;

        if !self
            .permissions
            .has_node_permission(&node, Permission::Write, account.as_ref())
            .await?
        {
            return Ok(Ok(false));
        }

        if let Some(data) = node.data_mut() {
            data.set_content(content);
        }

        node.timestamp = self.world.time_seconds();
        self.changes.save_node(&node).await?;

        Ok(Ok(true))
    }
}
