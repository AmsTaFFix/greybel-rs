use greyhack_world_core::{ComputerId, PersonId, Result, RouterId};
use greyhack_world_effects::BoxFuture;

pub trait NetworkCreation {
    /// Grey Hack `ServerMap.SpawnRouter`.
    fn add_network<'a>(&'a self, public_ip: &'a str) -> BoxFuture<'a, Result<RouterId>>;

    /// Grey Hack `NetworkLan.AddSmartPhone`.
    fn add_phone<'a>(
        &'a self,
        owner: ComputerId,
        npc: PersonId,
        user: &'a str,
        password: &'a str,
    ) -> BoxFuture<'a, Result<Option<ComputerId>>>;
}

pub trait NetworkRestoration {
    /// Grey Hack `Router.AdminRestoreNetwork`.
    fn restore_admin_network(&self, admin_computer: ComputerId) -> BoxFuture<'_, Result<()>>;

    /// Grey Hack `NetworkLan.HireNpc`.
    fn rebuild_npc_computer(&self, computer: ComputerId) -> BoxFuture<'_, Result<()>>;
}
