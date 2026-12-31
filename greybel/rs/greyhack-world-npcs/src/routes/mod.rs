mod admin;
mod admin_computer;
mod admin_network;
mod meta_mail;
mod protocol;
mod smtp;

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
    admin_computer::register::<W>(routes);
    admin_network::register::<W>(routes);
    meta_mail::register::<W>(routes);
    smtp::register::<W>(routes);
}
