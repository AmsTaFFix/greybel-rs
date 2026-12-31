use vm::machine::Privilege;

use crate::support::machine::create_arguments;

#[test]
fn should_run_scripts_as_the_signed_in_user() {
    assert_eq!(
        create_arguments("windows", r"\\Mac\share\run.ps1", Privilege::User),
        [
            "exec",
            "{5132b539-431d-41a8-b212-9573b3a00fd1}",
            "--current-user",
            "powershell",
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            r"\\Mac\share\launch.ps1",
            "-Script",
            r"\\Mac\share\run.ps1",
            "-RequestPath",
            "share/request.json",
        ]
    );
}

#[test]
fn should_run_administrator_scripts_as_the_system_account() {
    assert!(
        !create_arguments("windows", r"\\Mac\share\run.ps1", Privilege::Administrator)
            .contains(&"--current-user".to_owned())
    );
}

#[test]
fn should_run_linux_scripts_as_the_configured_user() {
    assert_eq!(
        create_arguments("linux", "share/run", Privilege::User),
        [
            "exec",
            "Ubuntu 24.04",
            "sudo",
            "--user",
            "me",
            "--set-home",
            "--",
            "bash",
            "share/run",
            "share/request.json",
        ]
    );
}

#[test]
fn should_run_linux_administrator_scripts_as_root() {
    assert_eq!(
        create_arguments("linux", "share/run", Privilege::Administrator)[..3],
        ["exec", "Ubuntu 24.04", "bash"]
    );
}
