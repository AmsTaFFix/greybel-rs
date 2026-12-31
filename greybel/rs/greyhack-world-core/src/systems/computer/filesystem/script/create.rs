use greyhack_behaviour::{
    FileData, MAX_FILES, MAX_FILES_PER_FOLDER, PermissionSet, calculate_file_size_mb,
    check_file_name, check_folder_name, path,
};

use super::failure::ScriptFileFailure;
use crate::systems::ScriptFileService;
use crate::{ComputerId, FileFailure, NodeDraft, Result};

impl ScriptFileService {
    /// Grey Hack `PlayerUtils.CrearArchivo`.
    pub async fn create_file_in(
        &self,
        computer: ComputerId,
        user: &str,
        folder_path: &str,
        name: &str,
        data: FileData,
    ) -> Result<Result<(), ScriptFileFailure>> {
        if self.sizes.count_files(computer).await? > MAX_FILES {
            return Ok(Err(FileFailure::TooManyFiles.into()));
        }

        if !path::is_valid(folder_path) {
            return Ok(Err(FileFailure::InvalidPath.into()));
        }

        let Some(folder) = self.lookup.find_folder(computer, folder_path, true).await? else {
            return Ok(Err(
                FileFailure::MissingFolder(folder_path.to_owned()).into()
            ));
        };
        let account = self.users.find_user(computer, user).await?;

        if !self
            .permissions
            .can_modify_contents(&folder, account.as_ref())
            .await?
        {
            return Ok(Err(ScriptFileFailure::NoCreatePermission {
                folder: folder_path.to_owned(),
                name: name.to_owned(),
            }));
        }

        if calculate_file_size_mb(data.size)
            > self.sizes.calculate_available_storage_mb(computer).await?
        {
            return Ok(Err(FileFailure::DiskFull.into()));
        }

        if self.lookup.list_children(&folder).await?.len() > MAX_FILES_PER_FOLDER {
            return Ok(Err(FileFailure::FolderFull.into()));
        }

        let node = NodeDraft::new_file(name, user, PermissionSet::from_folder_flag(false), data);

        self.changes.add_node(&folder, &node).await?;

        Ok(Ok(()))
    }

    /// Grey Hack `ComputerIntrinsics.touch`.
    pub async fn touch_file(
        &self,
        computer: ComputerId,
        user: &str,
        folder: &str,
        name: &str,
    ) -> Result<Option<Result<(), ScriptFileFailure>>> {
        if self.computer_rows.find_computer(computer).await?.is_none() {
            return Ok(None);
        }

        if let Err(refusal) = check_file_name(name) {
            return Ok(Some(Err(refusal.into())));
        }

        if self
            .lookup
            .find_entry(computer, &path::join(folder, name), true)
            .await?
            .is_some()
        {
            return Ok(Some(Err(ScriptFileFailure::ExistingEntry(name.to_owned()))));
        }

        Ok(Some(
            self.create_file_in(computer, user, folder, name, FileData::from_text(""))
                .await?,
        ))
    }

    /// A nonempty `symlink` creates a symlink instead.
    pub async fn create_folder_in(
        &self,
        computer: ComputerId,
        user: &str,
        folder_path: &str,
        name: &str,
        symlink: &str,
    ) -> Result<Result<(), ScriptFileFailure>> {
        if folder_path.is_empty() {
            return Ok(Err(ScriptFileFailure::EmptyPath));
        }

        if let Err(refusal) = check_folder_name(name) {
            return Ok(Err(refusal.into()));
        }

        let Some(folder) = self.lookup.find_folder(computer, folder_path, true).await? else {
            return Ok(Err(
                FileFailure::MissingFolder(folder_path.to_owned()).into()
            ));
        };
        let account = self.users.find_user(computer, user).await?;

        if !self
            .permissions
            .can_modify_contents(&folder, account.as_ref())
            .await?
        {
            return Ok(Err(FileFailure::NoPermission.into()));
        }

        let new_path = path::join(&folder.path, name);

        if self
            .lookup
            .find_entry(computer, &new_path, true)
            .await?
            .is_some()
        {
            return Ok(Err(ScriptFileFailure::ExistingEntry(name.to_owned())));
        }

        if self.sizes.count_files(computer).await? > MAX_FILES {
            return Ok(Err(ScriptFileFailure::TooManyFolders));
        }

        if self.lookup.list_children(&folder).await?.len() > MAX_FILES_PER_FOLDER {
            return Ok(Err(FileFailure::FolderFull.into()));
        }

        if path::has_too_many_folders(&new_path) {
            return Ok(Err(ScriptFileFailure::TooManySubfolders));
        }

        let mut node = NodeDraft::new_folder(name, user, PermissionSet::from_folder_flag(true));

        symlink.clone_into(&mut node.symlink);
        self.changes.add_node(&folder, &node).await?;

        Ok(Ok(()))
    }

    /// Grey Hack `ComputerIntrinsics.create_folder`.
    pub async fn create_folder(
        &self,
        computer: ComputerId,
        user: &str,
        folder: &str,
        name: &str,
    ) -> Result<Option<Result<(), ScriptFileFailure>>> {
        if self.computer_rows.find_computer(computer).await?.is_none() {
            return Ok(None);
        }

        Ok(Some(
            self.create_folder_in(computer, user, folder, name, "")
                .await?,
        ))
    }
}
