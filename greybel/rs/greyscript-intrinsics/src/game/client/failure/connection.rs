use greyhack_world_assets::GameTextTable;

use crate::protocol::{
    ConnectionFailure, LanFailure, LoginFailure, ServiceFailure, SmtpFailure, StartupFailure,
};

pub(in crate::game) const UNPAID_REMOTE: &str =
    "can't connect: the remote server has been temporarily disabled due to non-payment";

pub(in crate::game) const fn format_lan_failure(failure: LanFailure) -> &'static str {
    match failure {
        LanFailure::Unreachable => "Connection refused. Address unreachable",
        LanFailure::Firewall => "Connection refused. The target is behind a firewall.",
    }
}

pub(in crate::game) fn format_connection_failure(failure: &ConnectionFailure) -> String {
    match failure {
        ConnectionFailure::UnknownAddress => "ip address not found".to_owned(),
        ConnectionFailure::RouterUnavailable => "router is down".to_owned(),
        ConnectionFailure::MissingPort(port) => format!("can't connect: port {port} not found"),
        ConnectionFailure::MissingComputerPort(port) => {
            format!("can't connect: port {port} not found.")
        }
        ConnectionFailure::ClosedPort => "can't connect: port closed".to_owned(),
        ConnectionFailure::NoMachineBehindPort(port) => {
            format!("can't connect: There is no active machine behind the port {port}")
        }
        ConnectionFailure::ServiceNotBehindPort(port) => {
            format!("can't connect: service not found behind the port {port}")
        }
        ConnectionFailure::DisabledNetwork => UNPAID_REMOTE.to_owned(),
        ConnectionFailure::Startup(failures) => format_startup_failures(failures),
        ConnectionFailure::Lan(failure) => format_lan_failure(*failure).to_owned(),
    }
}

pub(in crate::game) fn format_startup_failures(failures: &[StartupFailure]) -> String {
    failures
        .iter()
        .map(|failure| match failure {
            StartupFailure::MissingKernelFile(path) => {
                format!("Kernel panic: missing {path} file.\n")
            }
            StartupFailure::MissingGraphicsFile(path) => {
                format!("Graphics error: {path} not found!\n")
            }
            StartupFailure::MissingSystemFile(path) => format!("Fatal error: {path} not found!\n"),
            StartupFailure::InvalidFile(path) => format!("Fatal error: {path} corrupted!\n"),
        })
        .collect()
}

pub(in crate::game) fn format_service_failure(failure: &ServiceFailure) -> String {
    match failure {
        ServiceFailure::NoInternet => "No internet access.".to_owned(),
        ServiceFailure::HostDown => "Remote host is down".to_owned(),
        ServiceFailure::MissingService(service) => format!("Unable to find service {service}"),
        ServiceFailure::InvalidServicePort => {
            "Invalid target service port configuration.".to_owned()
        }
        ServiceFailure::MissingPortForward => {
            "connection rejected: port forward removed by admin".to_owned()
        }
        ServiceFailure::MissingLibrary(library) => format!("Unable to connect: missing {library}"),
        ServiceFailure::InvalidLibrary(library) => format!("Unable to connect: invalid {library}"),
        ServiceFailure::MainRouterDown => {
            "Unable to connect: the main router of the network is down.".to_owned()
        }
        ServiceFailure::UnexpectedLibrary(name) => {
            format!("Unexpected library found. Not a valid {name} library.")
        }
        ServiceFailure::Lan(failure) => format_lan_failure(*failure).to_owned(),
        ServiceFailure::RemoteNetworkDown => {
            "Unable to connect: The target is not accessible due to a remote network connection error."
                .to_owned()
        }
    }
}

pub(in crate::game) fn format_login_failure(failure: &LoginFailure) -> String {
    match failure {
        LoginFailure::InvalidService => "Invalid service ID".to_owned(),
        LoginFailure::Connection(failure) => format_connection_failure(failure),
        LoginFailure::Service(failure) => format_service_failure(failure),
        LoginFailure::IncorrectPassword => "can't connect: incorrect user/password".to_owned(),
        LoginFailure::AccountInactive => read_inactive_account_text(),
    }
}

pub(in crate::game) fn format_smtp_failure(failure: SmtpFailure) -> String {
    match failure {
        SmtpFailure::InvalidAddress => "invalid IP address".to_owned(),
        SmtpFailure::HostDown => "host is down".to_owned(),
        SmtpFailure::UnknownHost => "host doesn't exist".to_owned(),
        SmtpFailure::UnknownAddress => "ip address not found".to_owned(),
        SmtpFailure::MissingPort(port) => format!("port {port} not found"),
        SmtpFailure::InvalidService => "invalid target service".to_owned(),
        SmtpFailure::MissingService => "service not found".to_owned(),
    }
}

pub(in crate::game) fn read_inactive_account_text() -> String {
    GameTextTable::english()
        .get("ACCOUNT_DISABLED")
        .unwrap_or("ACCOUNT_DISABLED")
        .to_owned()
}
