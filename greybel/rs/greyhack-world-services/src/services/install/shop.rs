use greyhack_behaviour::{
    DOWNLOADS_PATH, FIRST_VERSION, FileData, FileKind, HACK_SHOP_LIBRARIES, NetworkKind,
    PermissionSet, ROOT_USER, ServiceId, create_detail_key, path, shop_programs,
};
use greyhack_world_assets::{GameTextTable, Script};
use greyhack_world_core::{ComputerId, NodeDraft, Result};
use indexmap::IndexMap;

use crate::model::service_config::serialize_config;
use crate::services::InstallService;
use crate::{HttpConfig, RepositoryConfig, SoftwareInfo};

fn resolve_program_detail(name: &str) -> String {
    let key = create_detail_key(name);

    GameTextTable::english()
        .get(&key)
        .map_or(key, str::to_owned)
}

impl InstallService {
    pub async fn update_hackshop_libraries(
        &self,
        computer: ComputerId,
        folder: &str,
    ) -> Result<bool> {
        let Some(row) = self.networks.topology.find_computer(computer).await? else {
            return Ok(false);
        };

        if self
            .networks
            .settings
            .find_network(row.network)
            .await?
            .map(|network| network.kind)
            != Some(NetworkKind::HackShop)
        {
            return Ok(false);
        }

        let Some(folder) = self
            .files
            .lookup
            .find_folder(computer, folder, true)
            .await?
        else {
            return Ok(false);
        };
        let mut changed_flag = false;

        for kind in HACK_SHOP_LIBRARIES {
            let id = match self.files.find_latest_library(kind).await? {
                Some(id) => id,
                None => self.files.resolve_library_row(kind, FIRST_VERSION).await?,
            };
            let Some(latest_library) = self.files.libraries.find_library_identity(id).await? else {
                continue;
            };
            let name = kind.file_name();
            let current_node = self.files.lookup.find_child(&folder, &name).await?;

            if let Some(node) = &current_node
                && node
                    .data()
                    .is_some_and(|data| data.kind == FileKind::Library)
                && self
                    .files
                    .libraries
                    .find_library_of(node)
                    .await?
                    .is_some_and(|library| library.version == latest_library.version)
            {
                continue;
            }

            if let Some(node) = current_node {
                self.files.changes.remove_node(&node).await?;
            }

            let mut library = NodeDraft::new_file(
                &name,
                ROOT_USER,
                PermissionSet::from_folder_flag(false),
                FileData::from_library_size(FileData::calculate_binary_size(&name, true)),
            );

            library.library = Some(Box::new(id));
            self.files
                .changes
                .add_node_with(&folder, &library, async |id| Ok(*id))
                .await?;

            changed_flag = true;
        }

        Ok(changed_flag)
    }

    pub async fn configure_shop(&self, computer: ComputerId, kind: NetworkKind) -> Result<()> {
        let Some(downloads) = shop_programs(kind) else {
            return Ok(());
        };

        if !self
            .computers
            .processes
            .has_service(computer, ServiceId::Http)
            .await?
        {
            return Ok(());
        }

        let mut config: HttpConfig = self
            .files
            .lookup
            .read_content(computer, ServiceId::Http.config_path(), false)
            .await?
            .and_then(|content| serde_json::from_str(&content).ok())
            .unwrap_or_default();

        for (name, price) in downloads {
            let data = Script::find(name).map_or_else(
                || FileData::from_binary_size(FileData::calculate_binary_size(name, false)),
                |script| FileData::from_binary_source(script.source),
            );

            self.files
                .changes
                .write_file(computer, &path::join(DOWNLOADS_PATH, name), data)
                .await?;

            config.software.insert(
                (*name).to_owned(),
                SoftwareInfo {
                    description: resolve_program_detail(name),
                    price: *price,
                },
            );
        }

        self.files
            .changes
            .write_file(
                computer,
                ServiceId::Http.config_path(),
                FileData::from_text(&serialize_config(&config)),
            )
            .await?;

        if kind == NetworkKind::HackShop
            && self
                .computers
                .processes
                .has_service(computer, ServiceId::Repository)
                .await?
        {
            self.update_hackshop_libraries(computer, DOWNLOADS_PATH)
                .await?;

            let mut repository = RepositoryConfig {
                path_repo: DOWNLOADS_PATH.to_owned(),
                repo_sources: IndexMap::new(),
            };

            if let Some(folder) = self
                .files
                .lookup
                .find_folder(computer, DOWNLOADS_PATH, true)
                .await?
            {
                for file in self.files.lookup.list_files(&folder).await? {
                    repository
                        .repo_sources
                        .insert(file.name().to_owned(), resolve_program_detail(file.name()));
                }
            }

            self.files
                .changes
                .write_file(
                    computer,
                    ServiceId::Repository.config_path(),
                    FileData::from_text(&serialize_config(&repository)),
                )
                .await?;
        }

        Ok(())
    }
}
