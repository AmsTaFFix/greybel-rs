pub mod admin;

pub(crate) fn register(routes: &greyhack_world_router::RouteTable) {
    admin::register(routes);
}

use greyhack_world_core::WorldError;
use greyhack_world_programs::RouteError;

pub type OperationError = RouteError<WorldError>;
pub type Result<T, E = OperationError> = std::result::Result<T, E>;
