use greybel_interpreter::{PrintOptions, Stdout};

use super::failure::{
    format_apt_update_line, format_exploit_log, format_failure, format_lan_failure,
    format_login_failure,
};
use crate::protocol::{FloodWarning, NetUseFailure, PrintLine};

pub(crate) fn print_line(output: &dyn Stdout, line: &PrintLine) {
    let text = match line {
        PrintLine::AptUpdate(line) => format_apt_update_line(line),
        PrintLine::CaptureHandshake { bssid } => format!(
            "Waiting for beacon frame (BSSID: {bssid})\nSending Authentication Request (Open system) [ACK]\nAuthentication successful\nSending Association Request\nAssociation successful :-)"
        ),
        PrintLine::CaptureProgress { packets, acks } => {
            format!("Read {packets} packets (got {acks} ACKs)")
        }
        PrintLine::CaptureSaveFailure(failure) => format_failure("aireplay", failure)
            .expect("aireplay prints a capture-save failure"),
        PrintLine::KeyRecoveryFailure(failure) => {
            format_failure("aircrack", failure).expect("aircrack prints a key-recovery failure")
        }
        PrintLine::PayloadFailure(failure) => {
            format_failure("payload", failure).expect("payload prints an outside-library failure")
        }
        PrintLine::ExploitLog(log) => format_exploit_log(log),
        PrintLine::NetUseFailure { failure, address } => format_net_use_failure(failure, address),
        PrintLine::HiddenZonesWarning => "**Warning: One or more memory zones with possible vulnerabilities could not be scanned. Update your Metaxploit library.**".to_owned(),
        PrintLine::FloodStart { address, warning } => format_flood_start(address, *warning),
        PrintLine::FloodInterrupted => "remote connection interrupted".to_owned(),
        PrintLine::LoginFailure(failure) => format_login_failure(failure),
        PrintLine::EncryptionEnabled => "Encryption enabled...".to_owned(),
        PrintLine::LaunchFailure(failure) => {
            format_failure("launch", failure).expect("launch prints a launch refusal")
        }
    };

    output.print(&text, PrintOptions::default());
}

fn format_net_use_failure(failure: &NetUseFailure, address: &str) -> String {
    match failure {
        NetUseFailure::InvalidAddress => format!("Invalid ip address: {address}"),
        NetUseFailure::UnknownAddress => "Ip address not found.".to_owned(),
        NetUseFailure::MainRouterDown => {
            "net_use: the main router of the network is down.".to_owned()
        }
        NetUseFailure::Lan(failure) => format_lan_failure(*failure).to_owned(),
        NetUseFailure::UnknownComputer => "Error: LAN computer not found.".to_owned(),
        NetUseFailure::MissingPort => "Port not found.".to_owned(),
        NetUseFailure::ClosedPort => "can't connect: port closed.".to_owned(),
        NetUseFailure::InvalidLibrary(library) => format!("Error: Not a valid {library} library."),
        NetUseFailure::UnexpectedLibrary(name) => {
            format!("Unexpected library found. Not a valid {name} library.")
        }
    }
}

fn format_flood_start(address: &str, warning: FloodWarning) -> String {
    let warning = match warning {
        FloodWarning::None => "",
        FloodWarning::SuperAdmin => {
            "\nWarning: Super administrator detected. Additional DDoS traffic required."
        }
        FloodWarning::CrownShield => "\nWarning: DDoS traffic blocked by CrownShield.",
    };

    format!("Flooding {address}...\nPress Ctrl+C to stop{warning}")
}

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
