use greyhack_behaviour::{
    APT_CACHE_NAME, APT_CACHE_PATH, APT_SOURCES_PATH, AptSource, DOWNLOADS_PATH, FIRST_VERSION,
    FileKind, ServiceId, format_apt_sources, is_valid_ip, parse_apt_official, parse_apt_sources,
};
use greyhack_world_core::systems::network::connect::ServiceCheck;
use greyhack_world_core::{ComputerId, Result, WorldError};

use super::is_null_json;
use crate::services::Apt;
use crate::{AptFailure, Package, Repository, RepositoryConfig};

impl Apt {
    pub async fn repository(&self, address: &str) -> Result<Option<Repository>> {
        if !self.repositories.has_repository(address).await? {
            return Ok(None);
        }

        let mut packages = Vec::new();

        for (name, description, kind) in self.repositories.repository_rows(address).await? {
            let mut version = FIRST_VERSION.to_owned();

            if let Some(kind) = kind.map(|greyhack_world_storage::sql::Code(kind)| kind)
                && let Some(id) = self.files.find_latest_library(kind).await?
                && let Some(library) = self.files.libraries.find_library_identity(id).await?
            {
                version = library.version;
            }

            packages.push(Package {
                name,
                version,
                description,
                library: None,
            });
        }

        Ok(Some(Repository {
            address: address.to_owned(),
            packages,
        }))
    }

    pub async fn package(&self, address: &str, name: &str) -> Result<Option<Package>> {
        let Some((name, description, kind)) = self.repositories.package_row(address, name).await?
        else {
            return Ok(None);
        };
        let mut library = None;
        let mut version = FIRST_VERSION.to_owned();

        if let Some(kind) = kind.map(|greyhack_world_storage::sql::Code(kind)| kind)
            && let Some(id) = self.files.find_latest_library(kind).await?
            && let Some(identity) = self.files.libraries.find_library_identity(id).await?
        {
            version = identity.version;
            library = Some(id);
        }

        Ok(Some(Package {
            name,
            version,
            description,
            library,
        }))
    }

    pub async fn read_apt_sources(&self, computer: ComputerId) -> Result<Vec<AptSource>> {
        let content = self
            .files
            .lookup
            .read_content(computer, APT_SOURCES_PATH, true)
            .await?;

        if content.as_deref().is_some_and(is_null_json) {
            return Err(WorldError::GameCrash);
        }

        Ok(content.map_or_else(Vec::new, |content| parse_apt_sources(&content)))
    }

    pub async fn read_apt_cache_content(
        &self,
        computer: ComputerId,
    ) -> Result<Result<String, AptFailure>> {
        let Some(cache) = self
            .files
            .lookup
            .find_file(computer, APT_CACHE_PATH, true)
            .await?
        else {
            return Ok(Err(AptFailure::NoCache));
        };
        let Some(data) = cache.data() else {
            return Ok(Err(AptFailure::InvalidCache));
        };

        if data.command_name != APT_CACHE_NAME {
            return Ok(Err(AptFailure::InvalidCache));
        }

        Ok(Ok(data.content.clone()))
    }

    pub async fn read_apt_cache_official(
        &self,
        computer: ComputerId,
    ) -> Result<Result<bool, AptFailure>> {
        let content = match self.read_apt_cache_content(computer).await? {
            Ok(content) => content,
            Err(failure) => return Ok(Err(failure)),
        };

        if is_null_json(&content) {
            return Err(WorldError::GameCrash);
        }

        Ok(serde_json::from_str::<serde_json::Value>(&content)
            .map_err(|_| AptFailure::MalformedCache)
            .map(|_| parse_apt_official(&content)))
    }

    pub async fn read_apt_official(&self, computer: ComputerId) -> Result<bool> {
        let content = self
            .files
            .lookup
            .read_content(computer, APT_SOURCES_PATH, true)
            .await?;

        if content.as_deref().is_some_and(is_null_json) {
            return Err(WorldError::GameCrash);
        }

        Ok(content.is_some_and(|content| parse_apt_official(&content)))
    }

    pub async fn resolve_source_address(&self, source: &AptSource) -> Result<Option<String>> {
        if is_valid_ip(&source.address) {
            return Ok(Some(source.address.clone()));
        }

        self.networks.routers.resolve_domain(&source.address).await
    }

    pub async fn fetch_remote_repository(
        &self,
        source_computer: ComputerId,
        source: &AptSource,
        terminal_computers: &[ComputerId],
    ) -> Result<Result<(ComputerId, RepositoryConfig), AptFailure>> {
        let Some(address) = self.resolve_source_address(source).await? else {
            return Ok(Err(AptFailure::UnknownRepository(source.address.clone())));
        };
        let target = match self
            .networks
            .connect
            .connect_computer(source_computer, &address, source.port)
            .await?
        {
            Ok(target) => target,
            Err(failure) => return Ok(Err(AptFailure::Connection(failure))),
        };
        let public = self
            .networks
            .topology
            .read_public_ip(source_computer)
            .await?;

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
            return Ok(Err(AptFailure::Service(failure)));
        }

        let Some(node) = self
            .files
            .lookup
            .find_file(target, ServiceId::Repository.config_path(), true)
            .await?
        else {
            return Ok(Err(AptFailure::MissingConfig));
        };
        let Some(data) = node.data() else {
            return Ok(Err(AptFailure::MissingConfig));
        };

        if is_null_json(&data.content) {
            return Err(WorldError::GameCrash);
        }

        let Ok(config) = serde_json::from_str::<RepositoryConfig>(&data.content) else {
            return Ok(Err(AptFailure::MalformedConfig));
        };

        Ok(Ok((target, config)))
    }

    pub async fn resolve_source_package(
        &self,
        computer: ComputerId,
        source: &AptSource,
        name: &str,
        terminal_computers: &[ComputerId],
    ) -> Result<Result<(ComputerId, String), AptFailure>> {
        let (server, config) = match self
            .fetch_remote_repository(computer, source, terminal_computers)
            .await?
        {
            Ok(repository) => repository,
            Err(failure) => return Ok(Err(failure)),
        };

        self.installer
            .update_hackshop_libraries(server, DOWNLOADS_PATH)
            .await?;

        Ok(Ok((server, format!("{}/{name}", config.path_repo))))
    }

    async fn validate_sources_for_edit(&self, computer: ComputerId) -> Result<Option<AptFailure>> {
        let Some(node) = self
            .files
            .lookup
            .find_file(computer, APT_SOURCES_PATH, true)
            .await?
        else {
            return Ok(Some(AptFailure::MissingSources));
        };
        let Some(data) = node.data() else {
            return Ok(Some(AptFailure::BinarySources));
        };

        if data.kind == FileKind::Binary {
            return Ok(Some(AptFailure::BinarySources));
        }

        if is_null_json(&data.content) {
            return Err(WorldError::GameCrash);
        }

        if serde_json::from_str::<serde_json::Value>(&data.content).is_err() {
            return Ok(Some(AptFailure::MalformedSources));
        }

        Ok(None)
    }

    pub async fn add_apt_repository(
        &self,
        computer: ComputerId,
        repository: &str,
        port: u16,
    ) -> Result<Result<(), AptFailure>> {
        if let Some(failure) = self.validate_sources_for_edit(computer).await? {
            return Ok(Err(failure));
        }

        if !is_valid_ip(repository) {
            return Ok(Err(AptFailure::InvalidAddress(repository.to_owned())));
        }

        let mut sources = self.read_apt_sources(computer).await?;

        if sources.iter().any(|repo| repo.address == repository) {
            return Ok(Err(AptFailure::ListedRepository(repository.to_owned())));
        }

        let is_official_server = self.read_apt_official(computer).await?;

        sources.push(AptSource {
            address: repository.to_owned(),
            port,
        });
        self.write_apt_sources(computer, &sources, is_official_server)
            .await?;

        Ok(Ok(()))
    }

    pub async fn remove_apt_repository(
        &self,
        computer: ComputerId,
        repository: &str,
    ) -> Result<Result<(), AptFailure>> {
        if let Some(failure) = self.validate_sources_for_edit(computer).await? {
            return Ok(Err(failure));
        }

        let mut sources = self.read_apt_sources(computer).await?;

        if !sources.iter().any(|repo| repo.address == repository) {
            return Ok(Err(AptFailure::UnlistedRepository(repository.to_owned())));
        }

        let is_official_server = self.read_apt_official(computer).await?;

        sources.retain(|repo| repo.address != repository);
        self.write_apt_sources(computer, &sources, is_official_server)
            .await?;

        Ok(Ok(()))
    }
}

impl Apt {
    pub async fn write_apt_sources(
        &self,
        computer: ComputerId,
        sources: &[AptSource],
        is_official_server: bool,
    ) -> Result<()> {
        if let Some(mut node) = self
            .files
            .lookup
            .find_file(computer, APT_SOURCES_PATH, true)
            .await?
        {
            if let Some(data) = node.data_mut() {
                data.set_content(&format_apt_sources(sources, is_official_server));
            }

            self.files.changes.save_node(&node).await?;
        }

        Ok(())
    }
}
