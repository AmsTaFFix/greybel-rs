use duplex_channel::{Channel, ChannelOptions};
use duplex_client::Client;
use duplex_provider::{Provider, ProviderChannel};
use duplex_transport::{Driver, Transport};
use greybel_documents::PathResolution;
use greybel_documents_host_provider::HostProvider;
use greybel_documents_host_provider::protocol::client::Server;

use super::SetupError;
use crate::DeployObserver;
use crate::protocol::{Builder, DeployProgress, HookVersionNotice};

pub(crate) struct BuilderState<D: Driver> {
    pub builder: ProviderChannel<Builder, D>,
    pub server: Channel<Server, D>,
}

impl<D: Driver> BuilderState<D> {
    pub(super) fn new(
        transport: &Transport<D>,
        builder: Provider<Builder, D>,
    ) -> Result<Self, SetupError> {
        Ok(Self {
            builder: builder.listen()?,
            server: Client::new(transport, ChannelOptions::default())
                .connect()?
                .into_channel(),
        })
    }

    pub(crate) fn provider(&self, resolution: PathResolution) -> HostProvider<D> {
        HostProvider::new(self.server.clone(), resolution)
    }
}

impl<D: Driver> DeployObserver for BuilderState<D> {
    fn handle_hook_version(&self, notice: &HookVersionNotice<'_>) {
        let _ = self.builder.send(notice);
    }

    fn handle_progress(&self, progress: &DeployProgress<'_>) {
        let _ = self.builder.send(progress);
    }
}
