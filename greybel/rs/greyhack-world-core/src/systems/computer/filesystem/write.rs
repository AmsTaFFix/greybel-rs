use greyhack_behaviour::{FileData, PermissionSet, ROOT_USER, path};

use crate::systems::FileChangeService;
use crate::{ComputerId, Node, NodeDraft, Result};

impl FileChangeService {
    pub async fn ensure_folder(&self, computer: ComputerId, path: &str) -> Result<Option<Node>> {
        let Some(mut current) = self.lookup.find_root(computer).await? else {
            return Ok(None);
        };

        for (segment, full) in path::collect_steps(path) {
            current = match self.lookup.find_folder(computer, &full, false).await? {
                Some(folder) => folder,
                None => {
                    self.add_node(
                        &current,
                        &NodeDraft::new_folder(
                            segment,
                            ROOT_USER,
                            PermissionSet::from_folder_flag(true),
                        ),
                    )
                    .await?
                }
            };
        }

        Ok(Some(current))
    }

    pub async fn write_file(&self, computer: ComputerId, path: &str, data: FileData) -> Result<()> {
        self.write_file_as(computer, path, ROOT_USER, data).await
    }

    pub async fn write_file_as(
        &self,
        computer: ComputerId,
        path: &str,
        owner: &str,
        data: FileData,
    ) -> Result<()> {
        if let Some(mut file) = self.lookup.find_file(computer, path, false).await? {
            if let Some(contents) = file.data_mut() {
                *contents = data;

                return self.save_node(&file).await;
            }

            self.remove_node(&file).await?;
        }

        let Some(parent) = self.ensure_folder(computer, path::parent(path)).await? else {
            return Ok(());
        };

        self.add_node(
            &parent,
            &NodeDraft::new_file(
                path::file_name(path),
                owner,
                PermissionSet::from_folder_flag(false),
                data,
            ),
        )
        .await?;

        Ok(())
    }
}
