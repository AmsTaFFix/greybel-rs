use greyhack_behaviour::ServiceId;

use super::computer::COMPUTER_UNAVAILABLE;
use super::connection::{format_connection_failure, format_service_failure};
use super::file::format_file_failure;
use crate::protocol::{AptFailure, AptUpdateLine};

pub(super) fn format_apt_failure(intrinsic: &str, failure: &AptFailure) -> String {
    match failure {
        AptFailure::NoCache => {
            "/etc/apt/aptcache.bin not found. Launch apt with the update option to refresh the file"
                .to_owned()
        }
        AptFailure::InvalidCache => {
            "/etc/apt/aptcache.bin is not a valid apt cache. Launch apt with the update option to refresh the file"
                .to_owned()
        }
        AptFailure::InvalidAddress(address) => format!("{address} is not a valid IP"),
        AptFailure::ListedRepository(address) => {
            format!("{address} it is already added to sources.txt")
        }
        AptFailure::UnlistedRepository(address) => format!("{address} not found in sources.txt"),
        AptFailure::UnknownRepository(address) => format!("{address} repository not found"),
        AptFailure::NoMatch(term) => format!("{term} not found in any repository"),
        AptFailure::UnknownPackage(package) => format!("{package} not found in the server"),
        AptFailure::MissingPackageFile(package) => {
            format!("{package} does not exist in the server")
        }
        AptFailure::ComputerUnavailable => COMPUTER_UNAVAILABLE.to_owned(),
        AptFailure::MissingFolder(folder) => format!("{folder} not found."),
        AptFailure::NoSpace => "There is not enough free space on the hard disk.".to_owned(),
        AptFailure::NoPermission => "permission denied".to_owned(),
        AptFailure::Copy(failure) => format_file_failure("install", failure),
        AptFailure::NoInternet => format!("apt_{intrinsic}: No internet access."),
        AptFailure::EmptyPackageName => "package name can not be empty".to_owned(),
        AptFailure::MissingSources => "/etc/apt/sources.txt does not exist".to_owned(),
        AptFailure::BinarySources => "/etc/apt/sources.txt cannot be a binary file".to_owned(),
        AptFailure::MalformedSources => "/etc/apt/sources.txt content is malformed.".to_owned(),
        AptFailure::MalformedCache => {
            "/etc/apt/aptcache.bin content is malformed. Launch apt with the update option to refresh the file"
                .to_owned()
        }
        AptFailure::MissingLocalFile(name) => format!("{name} does not exist in this filesystem"),
        AptFailure::Connection(failure) => format_connection_failure(failure),
        AptFailure::Service(failure) => format_service_failure(failure),
        AptFailure::MissingConfig => format!(
            "{} does not exist in the server",
            ServiceId::Repository.config_path()
        ),
        AptFailure::MalformedConfig => format!(
            "{} file content is malformed in the server\n0",
            ServiceId::Repository.config_path()
        ),
        AptFailure::MalformedConfigUpgrade(package) => format!(
            "{} file content is malformed in the server\n{package} not found in the server",
            ServiceId::Repository.config_path()
        ),
        AptFailure::MissingRepositoryFolder => {
            "apt folder content does not exist in the server".to_owned()
        }
    }
}

pub(in crate::game) fn format_apt_update_line(line: &AptUpdateLine) -> String {
    match line {
        AptUpdateLine::MissingSources => {
            "/etc/apt/sources.txt does not exist...creating new file".to_owned()
        }
        AptUpdateLine::MalformedSources => "/etc/apt/sources.txt content is malformed".to_owned(),
        AptUpdateLine::UnknownRepository(source) => format!("{source} repository not found"),
        AptUpdateLine::Update(source) => format!("Updating: {source}"),
        AptUpdateLine::Connection(failure) => format_connection_failure(failure),
        AptUpdateLine::Service(failure) => format_service_failure(failure),
        AptUpdateLine::MissingConfig => format!(
            "{} does not exist in the server",
            ServiceId::Repository.config_path()
        ),
        AptUpdateLine::InvalidConfig => {
            format!(
                "Invalid {}. Binary file",
                ServiceId::Repository.config_path()
            )
        }
        AptUpdateLine::MalformedConfig => format!(
            "{} file content is malformed in the server",
            ServiceId::Repository.config_path()
        ),
    }
}
