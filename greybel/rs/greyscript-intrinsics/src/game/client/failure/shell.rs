use greyhack_behaviour::{SYSTEM_SERVICE_DAEMONS, path};

use super::computer::{COMPUTER_UNAVAILABLE, format_process_failure};
use crate::protocol::{ImportFailure, LaunchFailure, ShellFailure};

pub(in crate::game) const INVALID_SHELL: &str = "Invalid shell";

pub(in crate::game) fn format_invalid_password(token: &str) -> String {
    format!("Error: invalid character '{token}' in password argument.")
}

pub(in crate::game) fn format_launch_failure(failure: &LaunchFailure) -> String {
    match failure {
        LaunchFailure::CommandNotFound(path) => format!("{path}: command not found"),
        LaunchFailure::NotExecutable(name) => format!("{name} is not an executable file."),
        LaunchFailure::NotScript(command) if SYSTEM_SERVICE_DAEMONS.contains(&command.as_str()) => {
            format!("{command}: this service cannot be started or stopped manually.")
        }
        LaunchFailure::NotScript(_) => {
            "Error: only script-based commands can be used with this method.".to_owned()
        }
        LaunchFailure::NoPermission => "Can't launch program. Permission denied.".to_owned(),
        LaunchFailure::GuiUnavailable => "Error: Desktop GUI is not running.".to_owned(),
        LaunchFailure::InvalidParameter(token) => {
            format!("Error: invalid character '{token}' in program parameters.")
        }
        LaunchFailure::TooManyStackCalls => "Program interrupted. Too many stack calls.".to_owned(),
        LaunchFailure::Process(failure) => format_process_failure(*failure),
    }
}

pub(in crate::game) fn format_shell_failure(failure: &ShellFailure) -> String {
    match failure {
        ShellFailure::ComputerUnavailable => COMPUTER_UNAVAILABLE.to_owned(),
        ShellFailure::InvalidPasswordCharacter(token) => format_invalid_password(token),
        ShellFailure::MissingSource(path) => format!("Can't find {path}"),
        ShellFailure::MissingFolder(path) => format!("Can't find {}", path::parent(path)),
        ShellFailure::UnreadableSource(path) => {
            format!("Can't access to {path}. Permission denied.")
        }
        ShellFailure::BinarySource(name) => format!("Can't build {name}. Binary file"),
        ShellFailure::UnwritableFolder(folder) => {
            format!("Can't create binary in {folder}. Permission denied.")
        }
        ShellFailure::InvalidExtension(name) => format!("Can't build {name}. Invalid extension."),
        ShellFailure::EmptySource => "Can't compile. Source code is empty".to_owned(),
        ShellFailure::Import(failure) => {
            format!("Compiler Error: {}", format_import_failure(failure))
        }
    }
}

fn format_import_failure(failure: &ImportFailure) -> String {
    match failure {
        ImportFailure::RelativePath(path) => {
            format!("import_code: {path} it is not a valid absolute path")
        }
        ImportFailure::MissingFile(path) => format!("import_code: File path: {path} not found."),
        ImportFailure::ImportedTwice(path) => format!("{path} already imported."),
        ImportFailure::TooLarge => {
            "import_code: The 4mb limit for code inclusion has been exceeded".to_owned()
        }
        ImportFailure::BinaryFile(path) => format!("import_code: {path} is a binary file"),
        ImportFailure::NoImportPermission(path) => {
            format!("import_code: {path} does not allow to be imported")
        }
        ImportFailure::Unreadable(path) => format!("can't open {path}. Permission denied."),
    }
}
