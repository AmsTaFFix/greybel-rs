use super::connection::format_service_failure;
use crate::protocol::{
    MetaxploitFailure, RshellFailure, RshellRemoveFailure, WeaknessInfo, WeaknessRequirement,
};

pub(super) const fn format_metaxploit_failure(failure: MetaxploitFailure) -> &'static str {
    match failure {
        MetaxploitFailure::RshellNotRunning => "error: service rshelld is not running",
        MetaxploitFailure::RshellForwardMissing => {
            "error: rshell portforward is not configured correctly"
        }
    }
}

pub(super) fn format_rshell_failure(failure: &RshellFailure) -> String {
    match failure {
        RshellFailure::UnknownAddress(address) => {
            format!("rshell_client: IP address not found: {address}")
        }
        RshellFailure::MissingServer(port) => {
            format!("rshell_client: unable to find remote server at port {port}")
        }
        RshellFailure::Service(failure) => format_service_failure(failure),
        RshellFailure::Limit => {
            "rshell_client: connection refused. The server has reached its limit of 16 connections."
                .to_owned()
        }
    }
}

pub(super) const fn format_rshell_remove_failure(failure: RshellRemoveFailure) -> &'static str {
    match failure {
        RshellRemoveFailure::NoService => "error: service rshelld is not running",
        RshellRemoveFailure::ForwardMissing => {
            "error: rshell portforward is not configured correctly"
        }
        RshellRemoveFailure::CtfNetwork => {
            "rshell_remove: The service cannot be started on this network."
        }
        RshellRemoveFailure::ExpectedList => {
            "rshell_remove: expected a list of reverse shells or null"
        }
        RshellRemoveFailure::OnlyReverseShells => {
            "rshell_remove: list must contain only reverse shells"
        }
    }
}

pub(in crate::game) fn format_weakness(weakness: &WeaknessInfo) -> String {
    let mut text = format!(
        "{} <b>{}</b>. Buffer overflow.\n",
        weakness.details, weakness.unsec_value
    );

    for requirement in &weakness.requirements {
        text.push_str(&format_weakness_requirement(requirement));
    }

    text
}

fn format_weakness_requirement(requirement: &WeaknessRequirement) -> String {
    match requirement {
        WeaknessRequirement::Library { name, version } => {
            format!("* Using namespace <b>{name}</b> compiled at version >= <b>{version}</b>\n")
        }
        WeaknessRequirement::RegisteredUsers(count) => {
            format!("* Checking registered users equal to {count}.\n")
        }
        WeaknessRequirement::AnyActiveUser => "* Checking an active user.\n".to_owned(),
        WeaknessRequirement::RootActiveUser => "* Checking root active user.\n".to_owned(),
        WeaknessRequirement::GuestActiveUser => "* Checking guest active user.\n".to_owned(),
        WeaknessRequirement::PortForward(count) => {
            format!("* {count} port forwarding configured from router to the target computer.\n")
        }
        WeaknessRequirement::ConnGateway(count) => {
            format!("* {count} computers using this router as gateway.\n")
        }
        WeaknessRequirement::LocalNetwork => {
            "* Checking existing connection in the local network.\n".to_owned()
        }
        WeaknessRequirement::PathExist(path) => {
            format!("* Checking path {path} exists in the file system.\n")
        }
    }
}
