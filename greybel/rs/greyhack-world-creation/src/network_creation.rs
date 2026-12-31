use greyhack_world_core::{ComputerId, NetworkGeneration, PersonId, Result, RouterId, WorldRef};
use greyhack_world_effects::BoxFuture;

use crate::{ComputerOptions, NetworkGenerationService, NetworkOptions, RestoreService};

impl NetworkGeneration for NetworkGenerationService {
    fn find_or_generate_router<'a>(
        &'a self,
        _: &'a WorldRef,
        public_ip: &'a str,
    ) -> BoxFuture<'a, Result<Option<RouterId>>> {
        Box::pin(async move { self.router_or_generate(public_ip).await })
    }
}

impl greyhack_world_npcs::NetworkCreation for NetworkGenerationService {
    fn add_network<'a>(&'a self, public_ip: &'a str) -> BoxFuture<'a, Result<RouterId>> {
        Box::pin(async move {
            NetworkGenerationService::add_network(
                self,
                &NetworkOptions {
                    public_ip: Some(public_ip.to_owned()),
                    ..NetworkOptions::default()
                },
            )
            .await
        })
    }

    fn add_phone<'a>(
        &'a self,
        owner: ComputerId,
        npc: PersonId,
        user: &'a str,
        password: &'a str,
    ) -> BoxFuture<'a, Result<Option<ComputerId>>> {
        Box::pin(async move {
            NetworkGenerationService::add_phone(
                self,
                owner,
                npc,
                &ComputerOptions {
                    users: Some(vec![(user.to_owned(), password.to_owned())]),
                    ..ComputerOptions::default()
                },
            )
            .await
        })
    }
}

impl greyhack_world_npcs::NetworkRestoration for RestoreService {
    fn restore_admin_network(&self, admin_computer: ComputerId) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move { RestoreService::restore_admin_network(self, admin_computer).await })
    }

    fn rebuild_npc_computer(&self, computer: ComputerId) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move { RestoreService::rebuild_npc_computer(self, computer).await })
    }
}
