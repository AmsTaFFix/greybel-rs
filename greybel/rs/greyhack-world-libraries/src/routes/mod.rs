mod admin;
mod admin_network;
mod debug_library;
mod meta_lib;
mod metaxploit;
mod net_session;
mod protocol;

use greyhack_world_core::WorldError;
use greyhack_world_programs::RouteError;

pub type OperationError = RouteError<WorldError>;
pub type Result<T, E = OperationError> = std::result::Result<T, E>;

pub fn register<
    W: greyhack_world_router::WorldContext<Computer = greyhack_world_core::ComputerId> + 'static,
>(
    routes: &greyhack_world_router::RouteTable,
) {
    admin::register::<W>(routes);
    admin_network::register::<W>(routes);
    debug_library::register::<W>(routes);
    meta_lib::register::<W>(routes);
    metaxploit::register::<W>(routes);
    net_session::register::<W>(routes);
}
