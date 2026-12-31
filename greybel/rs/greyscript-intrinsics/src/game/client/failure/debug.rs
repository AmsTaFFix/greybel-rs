use std::fmt::Write as _;

use super::metaxploit::format_weakness;
use crate::protocol::{DebugFailure, DebugScan, UnitTestReport, ZeroDayObjectKind};

pub(super) fn format_debug_failure(failure: &DebugFailure) -> String {
    match failure {
        DebugFailure::IncorrectPassword => "Error: Incorrect password".to_owned(),
        DebugFailure::CredentialsInUse => {
            "Error: These credentials are being used by another person.".to_owned()
        }
        DebugFailure::LoginBlocked => {
            "Error: The maximum number of login attempts has been reached. Access blocked."
                .to_owned()
        }
        DebugFailure::MissingFile => "error: file not found".to_owned(),
        DebugFailure::OutsideLib => {
            "Payload failed. The library must be found on the /lib path".to_owned()
        }
        DebugFailure::Patched => {
            "Error: The library is patched against this vulnerability.".to_owned()
        }
        DebugFailure::NoVulnerability => {
            "Failed: No vulnerabilities have been found in the specified memory area.".to_owned()
        }
        DebugFailure::UnreachableResource(path) => {
            format!("Error acquiring partial object file. Unable to access to resource: {path}")
        }
        DebugFailure::ScanPatchPresent => "No potential issues have been found".to_owned(),
        DebugFailure::TestPatchPresent => "Test failed: No potential issues have been found".to_owned(),
        DebugFailure::InvalidPatchFile => {
            "error: The file to apply the patch cannot be binary".to_owned()
        }
        DebugFailure::IncorrectPatch => "error: The patch code is not correct.".to_owned(),
        DebugFailure::PatchAlreadyPresent => "The patch had already been applied.".to_owned(),
        DebugFailure::UnitTestLockout => {
            "Error: Previous unit test failed. Access denied.".to_owned()
        }
        DebugFailure::IncorrectErrorLines => {
            "Test failed: No errors have been found in one or more of the provided lines, or not all lines with errors have been provided.\nSuspicious activity on the API. Access blocked.".to_owned()
        }
    }
}

pub(in crate::game) fn format_debug_scan(scan: &DebugScan) -> String {
    let mut text = format!(
        "Potential problems have been found in the following code:\n\n{}",
        scan.description
    );

    if !scan.additional_descriptions.is_empty() {
        text.push_str("\n\n");
        text.push_str(&scan.additional_descriptions);
    }

    text.push_str("\n\n");

    for (index, line) in scan.code.split('\n').enumerate() {
        let _ = writeln!(text, "{:02}: {line}", index + 1);
    }

    text
}

pub(in crate::game) fn format_unit_test_report(report: &UnitTestReport) -> String {
    let mut info = format!(
        "A potential issue has been found in address {}\nThe following partial objects can be obtained:\n\n",
        report.address
    );

    for object in &report.objects {
        let kind = match object.kind {
            ZeroDayObjectKind::Computer => "Computer",
            ZeroDayObjectKind::File => "File",
        };

        let _ = writeln!(
            info,
            "* {kind} [{}]: {}",
            object.access,
            object.methods.join(", ")
        );
    }

    format!(
        "Starting testing in selected lines...\n{info}\n\nNew vulnerability found: {}",
        format_weakness(&report.vulnerability)
    )
}
