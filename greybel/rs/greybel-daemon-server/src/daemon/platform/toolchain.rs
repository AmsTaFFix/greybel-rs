use futures_util::future::LocalBoxFuture;

use crate::protocol::server::{
    ToolchainFailure, ToolchainInfo, ToolchainLookupFailure, ToolchainRequest,
};

pub trait ToolchainProvider {
    fn list(&self) -> LocalBoxFuture<'_, Vec<ToolchainInfo>>;

    fn locate<'a>(
        &'a self,
        toolchain: &'a ToolchainRequest,
        install_mode: ToolchainInstallMode,
    ) -> LocalBoxFuture<'a, Result<ToolchainInfo, ToolchainLookupFailure>>;

    fn remove<'a>(
        &'a self,
        version: &'a str,
    ) -> LocalBoxFuture<'a, Result<ToolchainInfo, ToolchainFailure>>;

    fn prune(&self, versions_in_use: Vec<String>) -> LocalBoxFuture<'_, ()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolchainInstallMode {
    Install,
    Lookup,
}
