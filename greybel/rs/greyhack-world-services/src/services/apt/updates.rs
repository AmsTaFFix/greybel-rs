use greyhack_behaviour::{
    APT_CACHE_NAME, APT_FOLDER, APT_SOURCES_PATH, DOWNLOADS_PATH, FileData, FileKind,
    OFFICIAL_OMISSIONS, PermissionSet, ROOT_USER, ServiceId, compare_versions, format_apt_sources,
    path,
};
use greyhack_world_core::systems::network::connect::ServiceCheck;
use greyhack_world_core::{
    ComputerId, ConnectionFailure, NodeDraft, Result, ServiceFailure, WorldError,
};
use indexmap::IndexMap;
use serde::Deserialize;

use super::is_null_json;
use crate::services::Apt;
use crate::{AptFailure, AptUpgradeReport, RepositoryConfig};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AptUpdateLine {
    MissingSources,
    MalformedSources,
    UnknownRepository(String),
    RepositoryUpdate(String),
    Connection(ConnectionFailure),
    Service(ServiceFailure),
    MissingConfig,
    InvalidConfig,
    MalformedConfig,
}

impl Apt {
    #[expect(
        clippy::too_many_lines,
        reason = "Apt update follows the game's source-file and per-repository error order"
    )]
    pub async fn update_apt_packages(
        &self,
        computer: ComputerId,
        terminal_computers: &[ComputerId],
    ) -> Result<Vec<AptUpdateLine>> {
        let source_file = self
            .files
            .lookup
            .find_file(computer, APT_SOURCES_PATH, true)
            .await?;

        if source_file.is_none() {
            if let Some(folder) = self
                .files
                .lookup
                .find_folder(computer, APT_FOLDER, true)
                .await?
            {
                let sources = NodeDraft::new_file(
                    "sources.txt",
                    ROOT_USER,
                    PermissionSet::from_folder_flag(false),
                    FileData::from_text(&format_apt_sources(&[], true)),
                );

                self.files.changes.add_node(&folder, &sources).await?;
            }

            return Ok(vec![AptUpdateLine::MissingSources]);
        }

        if source_file
            .as_ref()
            .is_some_and(|node| node.data().is_some_and(|data| is_null_json(&data.content)))
        {
            return Err(WorldError::GameCrash);
        }

        if source_file.as_ref().is_some_and(|node| {
            node.data().is_some_and(|data| {
                serde_json::from_str::<serde_json::Value>(&data.content).is_err()
            })
        }) {
            return Ok(vec![AptUpdateLine::MalformedSources]);
        }

        let sources = self.read_apt_sources(computer).await?;
        let is_official_server = self.read_apt_official(computer).await?;
        let mut update_lines = Vec::new();
        let mut servers = serde_json::Map::new();

        for source in &sources {
            let Some(address) = self.resolve_source_address(source).await? else {
                update_lines.push(AptUpdateLine::UnknownRepository(source.address.clone()));
                continue;
            };

            update_lines.push(AptUpdateLine::RepositoryUpdate(source.address.clone()));

            let target = match self
                .networks
                .connect
                .connect_computer(computer, &address, source.port)
                .await?
            {
                Ok(target) => target,
                Err(failure) => {
                    update_lines.push(AptUpdateLine::Connection(failure));
                    continue;
                }
            };
            let public = self.networks.topology.read_public_ip(computer).await?;

            if let Some(failure) = self
                .networks
                .connect
                .check_service(&ServiceCheck {
                    target,
                    service: ServiceId::Repository,
                    source: &public,
                    address: &address,
                    port: source.port,
                    firewall: false,
                    terminal_computers,
                })
                .await?
            {
                update_lines.push(AptUpdateLine::Service(failure));
                continue;
            }

            let Some(node) = self
                .files
                .lookup
                .find_file(target, ServiceId::Repository.config_path(), true)
                .await?
            else {
                update_lines.push(AptUpdateLine::MissingConfig);
                continue;
            };

            let Some(data) = node.data() else {
                update_lines.push(AptUpdateLine::InvalidConfig);
                continue;
            };

            if data.kind == greyhack_behaviour::FileKind::Binary {
                update_lines.push(AptUpdateLine::InvalidConfig);
                continue;
            }

            if is_null_json(&data.content) {
                return Err(WorldError::GameCrash);
            }

            let Ok(config) = serde_json::from_str::<RepositoryConfig>(&data.content) else {
                update_lines.push(AptUpdateLine::MalformedConfig);
                continue;
            };

            servers.insert(
                address,
                serde_json::json!({
                    "serverName": source.address,
                    "serverPort": source.port,
                    "pkgList": config.repo_sources,
                }),
            );
        }

        let cache = serde_json::json!({
            "official_server": is_official_server,
            "serverList": servers,
        })
        .to_string();
        let data = FileData {
            kind: greyhack_behaviour::FileKind::Binary,
            content: cache,
            ..FileData::default()
        };
        let node = NodeDraft::new_file(
            APT_CACHE_NAME,
            ROOT_USER,
            PermissionSet::from_folder_flag(false),
            data,
        );

        if let Some(folder) = self
            .files
            .lookup
            .find_folder(computer, APT_FOLDER, true)
            .await?
        {
            self.files.changes.add_node(&folder, &node).await?;
        }

        Ok(update_lines)
    }

    pub async fn validate_apt_cache(&self, computer: ComputerId) -> Result<Result<(), AptFailure>> {
        Ok(self.read_apt_cache_official(computer).await?.map(|_| ()))
    }

    #[expect(
        clippy::too_many_lines,
        reason = "Repository connection, config, and package-version checks follow C# order"
    )]
    async fn check_repository_upgrade(
        &self,
        computer: ComputerId,
        file_path: &str,
        name: &str,
        address: &str,
        server: &CachedServer,
        terminal_computers: &[ComputerId],
    ) -> Result<RepositoryUpgrade> {
        let target = match self
            .networks
            .connect
            .connect_computer(computer, address, server.server_port)
            .await?
        {
            Ok(target) => target,
            Err(failure) => return Ok(RepositoryUpgrade::Failure(AptFailure::Connection(failure))),
        };
        let public = self.networks.topology.read_public_ip(computer).await?;

        if let Some(failure) = self
            .networks
            .connect
            .check_service(&ServiceCheck {
                target,
                service: ServiceId::Repository,
                source: &public,
                address,
                port: server.server_port,
                firewall: false,
                terminal_computers,
            })
            .await?
        {
            return Ok(RepositoryUpgrade::Failure(AptFailure::Service(failure)));
        }

        let Some(node) = self
            .files
            .lookup
            .find_file(target, ServiceId::Repository.config_path(), true)
            .await?
        else {
            return Ok(RepositoryUpgrade::Failure(AptFailure::MissingConfig));
        };
        let Some(data) = node.data() else {
            return Ok(RepositoryUpgrade::Failure(AptFailure::MissingConfig));
        };

        self.installer
            .update_hackshop_libraries(target, DOWNLOADS_PATH)
            .await?;

        if is_null_json(&data.content) {
            return Err(WorldError::GameCrash);
        }

        let Ok(config) = serde_json::from_str::<RepositoryConfig>(&data.content) else {
            return Ok(RepositoryUpgrade::MalformedConfig);
        };

        if self
            .files
            .lookup
            .find_folder(target, &config.path_repo, true)
            .await?
            .is_none()
        {
            return Ok(RepositoryUpgrade::Failure(
                AptFailure::MissingRepositoryFolder,
            ));
        }

        let remote_path = path::join(&config.path_repo, name);

        if self
            .files
            .lookup
            .find_file(target, &remote_path, true)
            .await?
            .is_none()
        {
            return Ok(RepositoryUpgrade::Failure(AptFailure::MissingPackageFile(
                name.to_owned(),
            )));
        }

        let Some(local_file) = self
            .files
            .lookup
            .find_file(computer, file_path, true)
            .await?
        else {
            return Ok(RepositoryUpgrade::Failure(AptFailure::MissingLocalFile(
                name.to_owned(),
            )));
        };
        let remote_file = self
            .files
            .lookup
            .find_file(target, &remote_path, true)
            .await?
            .expect("the file was found");

        if local_file
            .data()
            .is_some_and(|data| data.kind == FileKind::Library)
            && remote_file
                .data()
                .is_some_and(|data| data.kind == FileKind::Library)
        {
            let local_version = self
                .files
                .libraries
                .find_file_library(computer, file_path, true)
                .await?
                .map(|library| library.version)
                .or_else(|| {
                    local_file
                        .data()
                        .and_then(|data| parse_serialized_library_version(&data.content))
                });
            let remote_version = self
                .files
                .libraries
                .find_file_library(target, &remote_path, true)
                .await?
                .map(|library| library.version)
                .or_else(|| {
                    remote_file
                        .data()
                        .and_then(|data| parse_serialized_library_version(&data.content))
                });
            let (Some(local_version), Some(remote_version)) = (local_version, remote_version)
            else {
                return Ok(RepositoryUpgrade::MalformedConfig);
            };

            return Ok(RepositoryUpgrade::Availability(
                compare_versions(&remote_version, &local_version).is_gt(),
            ));
        }

        Ok(RepositoryUpgrade::Availability(
            match (local_file.data(), remote_file.data()) {
                (Some(local_data), Some(remote_data)) => local_data.content != remote_data.content,
                _ => false,
            },
        ))
    }

    pub async fn check_apt_upgrade(
        &self,
        computer: ComputerId,
        file_path: &str,
        terminal_computers: &[ComputerId],
    ) -> Result<AptUpgradeReport> {
        if self
            .networks
            .topology
            .find_computer(computer)
            .await?
            .is_none()
        {
            return Ok(AptUpgradeReport::new(Err(AptFailure::UnavailableComputer)));
        }

        if !self
            .networks
            .reach
            .is_network_active(computer, terminal_computers)
            .await?
        {
            return Ok(AptUpgradeReport::new(Err(AptFailure::NoInternet)));
        }

        let content = match self.read_apt_cache_content(computer).await? {
            Ok(content) => content,
            Err(failure) => return Ok(AptUpgradeReport::new(Err(failure))),
        };

        if file_path.is_empty() {
            return Ok(AptUpgradeReport::new(Err(AptFailure::EmptyPackageName)));
        }

        if is_null_json(&content) {
            return Err(WorldError::GameCrash);
        }

        let Ok(cache) = serde_json::from_str::<AptCache>(&content) else {
            return Ok(AptUpgradeReport::new(Err(AptFailure::MalformedCache)));
        };
        let name = path::file_name(file_path);

        if cache.official_server
            && !OFFICIAL_OMISSIONS.contains(&name)
            && let Some(latest_library) = self.resolve_official_library(name).await?
            && let Some(latest_identity) = self
                .files
                .libraries
                .find_library_identity(latest_library)
                .await?
        {
            if self
                .files
                .lookup
                .find_file(computer, file_path, true)
                .await?
                .is_none()
            {
                return Ok(AptUpgradeReport::new(Err(AptFailure::MissingLocalFile(
                    name.to_owned(),
                ))));
            }

            return Ok(AptUpgradeReport::new(Ok(self
                .files
                .libraries
                .find_file_library(computer, file_path, true)
                .await?
                .is_some_and(|library| {
                    compare_versions(&latest_identity.version, &library.version).is_gt()
                }))));
        }

        let mut malformed_repositories = 0;

        for (address, server) in &cache.server_list {
            if !server.package_list.contains_key(name) {
                continue;
            }

            match self
                .check_repository_upgrade(
                    computer,
                    file_path,
                    name,
                    address,
                    server,
                    terminal_computers,
                )
                .await?
            {
                RepositoryUpgrade::Availability(has_upgrade) => {
                    return Ok(AptUpgradeReport {
                        result: Ok(has_upgrade),
                        malformed_repositories,
                    });
                }
                RepositoryUpgrade::Failure(failure) => {
                    return Ok(AptUpgradeReport {
                        result: Err(failure),
                        malformed_repositories,
                    });
                }
                RepositoryUpgrade::MalformedConfig => malformed_repositories += 1,
            }
        }

        Ok(AptUpgradeReport {
            result: Err(AptFailure::UnknownPackage(name.to_owned())),
            malformed_repositories,
        })
    }
}

enum RepositoryUpgrade {
    Availability(bool),
    Failure(AptFailure),
    MalformedConfig,
}

fn parse_serialized_library_version(content: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct SerializedLibrary {
        version: SerializedVersion,
    }

    #[derive(Deserialize)]
    struct SerializedVersion {
        version: [u32; 3],
    }

    let library = serde_json::from_str::<SerializedLibrary>(content).ok()?;
    let [major, minor, patch] = library.version.version;

    Some(format!("{major}.{minor}.{patch}"))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct AptCache {
    pub(crate) official_server: bool,
    #[serde(rename = "serverList")]
    pub(crate) server_list: IndexMap<String, CachedServer>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct CachedServer {
    #[serde(rename = "serverPort")]
    pub(crate) server_port: u16,
    #[serde(rename = "pkgList")]
    pub(crate) package_list: IndexMap<String, serde_json::Value>,
}
