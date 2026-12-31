mod crypto;
mod metaxploit;
mod net_session;
mod protocol;

use greyhack_world_core::WorldError;
use greyhack_world_programs::RouteError;

pub type OperationError = RouteError<WorldError>;
pub type Result<T, E = OperationError> = std::result::Result<T, E>;

pub fn register<
    W: greyhack_world_router::WorldContext<
            Computer = greyhack_world_core::ComputerId,
            Error = greyhack_world_core::WorldError,
        > + 'static,
>(
    routes: &greyhack_world_router::RouteTable,
) {
    crypto::register::<W>(routes);
    metaxploit::register::<W>(routes);
    net_session::register::<W>(routes);
}
