use std::rc::Rc;

use greyhack_behaviour::{calculate_stored_file_size_mb, path};
use greyhack_world_modules::Dep;

use crate::storage::{HardwareRepository, NodeRepository};
use crate::systems::FileLookup;
use crate::{ComputerId, Node, Result};

impl FileSizeService {
    /// Grey Hack `GetTotalFicheros`.
    pub async fn count_files(&self, computer: ComputerId) -> Result<usize> {
        self.node_rows.count_below(computer, path::ROOT).await
    }

    pub async fn count_descendants(&self, folder: &Node) -> Result<usize> {
        self.node_rows
            .count_below(folder.computer, &folder.path)
            .await
    }

    /// With `metadata`, folders and text files add 14,000 bytes (`GetSizeBytes`).
    pub async fn calculate_size(&self, node: &Node, metadata: bool) -> Result<u64> {
        if !node.is_folder() || node.is_symlink() {
            return Ok(node.own_size(metadata));
        }

        let below = self
            .node_rows
            .list_tree_below(node.computer, &node.path)
            .await?;

        Ok(node.own_size(metadata)
            + below
                .iter()
                .map(|node| node.own_size(metadata))
                .sum::<u64>())
    }

    pub async fn calculate_available_storage_mb(&self, computer: ComputerId) -> Result<f64> {
        let Some(root) = self.lookup.find_root(computer).await? else {
            return Ok(0.0);
        };
        let usage_mb = calculate_stored_file_size_mb(self.calculate_size(&root, false).await?);
        let capacity_mb = self
            .hardware_rows
            .read_hardware(computer)
            .await?
            .disk_capacity_mb();

        Ok(f64::from(capacity_mb - usage_mb))
    }
}

pub struct FileSizeService {
    pub(crate) node_rows: Rc<NodeRepository>,
    pub(crate) hardware_rows: Rc<HardwareRepository>,
    pub(crate) lookup: Dep<FileLookup>,
}

impl FileSizeService {
    pub(crate) fn new(
        registry: &Rc<greyhack_world_modules::Registry>,
        node_rows: Rc<NodeRepository>,
        hardware_rows: Rc<HardwareRepository>,
    ) -> Self {
        Self {
            node_rows,
            hardware_rows,
            lookup: registry.request(),
        }
    }
}
