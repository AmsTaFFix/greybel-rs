pub mod conversions;

mod admin;
pub mod computer;
pub mod file;
pub mod port;
pub mod router;

use greyhack_world_programs::RouteError;
use greyhack_world_programs::protocol::ScriptFailure;

use crate::objects::Access;
use crate::{Computer, ComputerId, Node, WorldError};

pub type OperationError = RouteError<WorldError>;
pub type Result<T> = std::result::Result<T, OperationError>;

pub(crate) async fn find_computer(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    access: &Access,
) -> Result<Option<Computer>> {
    Ok(world
        .module::<crate::CoreModule>()
        .networks
        .topology
        .find_computer(access.computer)
        .await?)
}

pub(crate) async fn find_node(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    file: &crate::FileRef,
) -> Result<Option<Node>> {
    Ok(world
        .module::<crate::CoreModule>()
        .files
        .lookup
        .find_node(file.access.computer, file.node)
        .await?)
}

/// Grey Hack `Computer.IsNetworkActive` of `GreyInterpreter.GetPlayerComputer`.
pub async fn require_connection(
    world: &impl greyhack_world_router::WorldContext<Computer = crate::ComputerId>,
    terminal_computers: &[ComputerId],
) -> Result<()> {
    if world
        .module::<crate::CoreModule>()
        .networks
        .reach
        .is_network_active(
            world.module::<crate::CoreModule>().world.clone().player(),
            terminal_computers,
        )
        .await?
    {
        Ok(())
    } else {
        Err(OperationError::Script(ScriptFailure::NoConnection))
    }
}

pub fn register<W: greyhack_world_router::WorldContext<Computer = crate::ComputerId> + 'static>(
    routes: &greyhack_world_router::RouteTable,
) {
    admin::register::<W>(routes);
    computer::register::<W>(routes);
    file::register::<W>(routes);
    router::register::<W>(routes);
}
