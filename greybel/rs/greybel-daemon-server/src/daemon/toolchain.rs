use super::platform::{ToolchainInstallMode, ToolchainProvider, UnavailableFeature};
use super::{Daemon, Platform};
use crate::protocol::server::{
    StartFailure, ToolchainFailure, ToolchainInfo, ToolchainLookupFailure, ToolchainRequest,
};

pub(super) struct ToolchainService<'a, P: Platform> {
    daemon: &'a Daemon<P>,
}

impl<'a, P: Platform> ToolchainService<'a, P> {
    pub(super) const fn new(daemon: &'a Daemon<P>) -> Self {
        Self { daemon }
    }

    pub(super) async fn list(&self) -> Vec<ToolchainInfo> {
        match self.daemon.platform.toolchains() {
            Ok(provider) => provider.list().await,
            Err(_) => Vec::new(),
        }
    }

    pub(super) async fn locate(
        &self,
        toolchain: &ToolchainRequest,
        install_mode: ToolchainInstallMode,
    ) -> Result<ToolchainInfo, ToolchainLookupFailure> {
        let provider = self
            .provider()
            .map_err(|error| ToolchainLookupFailure::Toolchain {
                message: error.message,
            })?;
        let info = provider.locate(toolchain, install_mode).await?;

        provider.prune(self.versions_in_use()).await;

        Ok(info)
    }

    pub(super) async fn remove(&self, version: &str) -> Result<ToolchainInfo, ToolchainFailure> {
        let provider = self
            .provider()
            .map_err(|error| ToolchainFailure::Unavailable {
                message: error.message,
            })?;

        if self
            .versions_in_use()
            .iter()
            .any(|used_version| used_version == version)
        {
            return Err(ToolchainFailure::InUse {
                version: version.to_owned(),
            });
        }

        provider.remove(version).await
    }

    pub(super) async fn prune(&self) {
        if let Ok(provider) = self.provider() {
            provider.prune(self.versions_in_use()).await;
        }
    }

    fn versions_in_use(&self) -> Vec<String> {
        let mut versions = self.daemon.tasks.toolchain_versions();

        versions.push(self.daemon.platform.connection_policy().info().version);

        versions
    }

    fn provider(&self) -> Result<&'a dyn ToolchainProvider, UnavailableFeature> {
        self.daemon.platform.toolchains()
    }
}

impl From<ToolchainLookupFailure> for StartFailure {
    fn from(failure: ToolchainLookupFailure) -> Self {
        match failure {
            ToolchainLookupFailure::Toolchain { message } => Self::Toolchain { message },
        }
    }
}
