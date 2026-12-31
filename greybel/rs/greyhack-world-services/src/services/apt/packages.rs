use greyhack_behaviour::{
    APT_PACKAGE_SIZE, FileData, FileKind, LibraryKind, OFFICIAL_OMISSIONS, OFFICIAL_SERVER,
    PermissionSet, ROOT_USER, calculate_file_size_mb, default_apt_install_folder, path,
};
use greyhack_world_core::{ComputerId, LibraryId, NodeDraft, Result, WorldError};

use super::is_null_json;
use super::updates::AptCache;
use crate::services::Apt;
use crate::{AptFailure, PackageEntry, RepositoryConfig};

pub(super) fn list_official_packages() -> impl Iterator<Item = PackageEntry> {
    LibraryKind::ALL
        .iter()
        .map(|kind| kind.file_name())
        .filter(|name| !OFFICIAL_OMISSIONS.contains(&name.as_str()))
        .map(|name| PackageEntry {
            name,
            description: None,
        })
}

pub(super) fn list_repository_packages(
    config: &RepositoryConfig,
) -> impl Iterator<Item = PackageEntry> {
    config
        .repo_sources
        .iter()
        .map(|(name, description)| PackageEntry {
            name: name.clone(),
            description: Some(description.clone()),
        })
}

impl Apt {
    #[expect(
        clippy::too_many_lines,
        reason = "Apt install preserves the game's validation and repository error order"
    )]
    pub async fn install_apt_package(
        &self,
        computer: ComputerId,
        user: &str,
        package: &str,
        folder: &str,
        terminal_computers: &[ComputerId],
    ) -> Result<Result<(), AptFailure>> {
        if !self
            .networks
            .reach
            .is_network_active(computer, terminal_computers)
            .await?
        {
            return Ok(Err(AptFailure::NoInternet));
        }

        let content = match self.read_apt_cache_content(computer).await? {
            Ok(content) => content,
            Err(failure) => return Ok(Err(failure)),
        };

        if is_null_json(&content) {
            return Err(WorldError::GameCrash);
        }

        let Ok(cache) = serde_json::from_str::<AptCache>(&content) else {
            return Ok(Err(AptFailure::MalformedCache));
        };
        let is_official_server = cache.official_server;

        if is_official_server
            && !OFFICIAL_OMISSIONS.contains(&package)
            && let Some(library) = self.resolve_official_library(package).await?
        {
            let folder = if folder.is_empty() {
                default_apt_install_folder(true)
            } else {
                folder
            };
            let mut node = NodeDraft::new_file(
                package,
                user,
                PermissionSet::from_folder_flag(false),
                FileData::from_library_size(APT_PACKAGE_SIZE),
            );

            node.library = Some(Box::new(library));

            if self
                .networks
                .topology
                .find_computer(computer)
                .await?
                .is_none()
            {
                return Ok(Err(AptFailure::UnavailableComputer));
            }

            let Some(target) = self
                .files
                .lookup
                .find_folder(computer, folder, true)
                .await?
            else {
                return Ok(Err(AptFailure::MissingFolder(folder.to_owned())));
            };

            if calculate_file_size_mb(APT_PACKAGE_SIZE)
                > self
                    .files
                    .sizes
                    .calculate_available_storage_mb(computer)
                    .await?
            {
                return Ok(Err(AptFailure::NoSpace));
            }

            let user = self.computers.users.find_user(computer, user).await?;

            if !self
                .files
                .permissions
                .can_modify_contents(&target, user.as_ref())
                .await?
            {
                return Ok(Err(AptFailure::NoPermission));
            }

            self.files
                .changes
                .add_node_with(&target, &node, async |id| Ok(*id))
                .await?;

            return Ok(Ok(()));
        }

        for (address, server_entry) in &cache.server_list {
            if !server_entry.package_list.contains_key(package) {
                continue;
            }

            let source = greyhack_behaviour::AptSource {
                address: address.clone(),
                port: server_entry.server_port,
            };
            let (server, source_path) = match self
                .resolve_source_package(computer, &source, package, terminal_computers)
                .await?
            {
                Ok(package) => package,
                Err(AptFailure::UnknownRepository(_)) => continue,
                Err(failure) => return Ok(Err(failure)),
            };

            if self
                .files
                .lookup
                .find_folder(server, path::parent(&source_path), true)
                .await?
                .is_none()
            {
                return Ok(Err(AptFailure::MissingRepositoryFolder));
            }

            let Some(node) = self
                .files
                .lookup
                .find_file(server, &source_path, true)
                .await?
            else {
                return Ok(Err(AptFailure::MissingPackageFile(package.to_owned())));
            };
            let folder = if folder.is_empty() {
                default_apt_install_folder(
                    node.data()
                        .is_some_and(|data| data.kind == FileKind::Library),
                )
            } else {
                folder
            };

            return Ok(self
                .files
                .changes
                .copy_between((server, ROOT_USER), &source_path, (computer, user), folder)
                .await?
                .map(|_| ())
                .map_err(AptFailure::CopyFailure));
        }

        Ok(Err(AptFailure::UnknownPackage(package.to_owned())))
    }

    pub async fn resolve_official_library(&self, name: &str) -> Result<Option<LibraryId>> {
        match LibraryKind::from_file_name(name) {
            Some(kind) => self.files.find_latest_library(kind).await,
            None => Ok(None),
        }
    }

    pub async fn search_apt_packages(
        &self,
        computer: ComputerId,
        term: &str,
        terminal_computers: &[ComputerId],
    ) -> Result<Result<Vec<PackageEntry>, AptFailure>> {
        let is_official_server = match self.read_apt_cache_official(computer).await? {
            Ok(is_official_server) => is_official_server,
            Err(failure) => return Ok(Err(failure)),
        };
        let mut packages = Vec::new();

        if is_official_server {
            packages.extend(list_official_packages().filter(|package| package.name.contains(term)));
        }

        for source in &self.read_apt_sources(computer).await? {
            if let Ok((_, config)) = self
                .fetch_remote_repository(computer, source, terminal_computers)
                .await?
            {
                packages.extend(
                    list_repository_packages(&config).filter(|package| package.name.contains(term)),
                );
            }
        }

        Ok(if packages.is_empty() {
            Err(AptFailure::NoMatch(term.to_owned()))
        } else {
            Ok(packages)
        })
    }

    pub async fn show_apt_repository(
        &self,
        computer: ComputerId,
        repository: &str,
        terminal_computers: &[ComputerId],
    ) -> Result<Result<Vec<PackageEntry>, AptFailure>> {
        if let Err(failure) = self.read_apt_cache_content(computer).await? {
            return Ok(Err(failure));
        }

        if repository == OFFICIAL_SERVER {
            return Ok(Ok(list_official_packages().collect()));
        }

        if let Err(failure) = self.read_apt_cache_official(computer).await? {
            return Ok(Err(failure));
        }

        for source in &self.read_apt_sources(computer).await? {
            if source.address != repository {
                continue;
            }

            let Ok((_, config)) = self
                .fetch_remote_repository(computer, source, terminal_computers)
                .await?
            else {
                continue;
            };

            return Ok(Ok(list_repository_packages(&config).collect()));
        }

        Ok(Err(AptFailure::UnknownRepository(repository.to_owned())))
    }
}
