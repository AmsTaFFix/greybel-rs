use std::path::Path;

use vm::config::{GuestSystem, Provider, ShareMapping, VmConfig};

use crate::support::MACHINE_CONFIG;

#[test]
fn should_read_a_machine() {
    let config = VmConfig::parse(MACHINE_CONFIG).expect("a valid config");
    let machine = config.machine("windows").expect("the machine");

    assert_eq!(machine.provider, Provider::Parallels);
    assert_eq!(machine.system, GuestSystem::Windows);
    assert_eq!(machine.repository, r"C:\src\greybel-rs");
    assert_eq!(machine.prlctl, None);
}

#[test]
fn should_name_the_configured_machines_for_an_unknown_one() {
    let config = VmConfig::parse(MACHINE_CONFIG).expect("a valid config");
    let error = config.machine("macos").expect_err("no such machine");

    assert_eq!(
        error.to_string(),
        "no machine `macos`; configured: linux, windows"
    );
}

#[test]
fn should_reject_unknown_fields() {
    let error = VmConfig::parse("[machines.windows]\nprovider = \"parallels\"\nmemory = 4\n")
        .expect_err("an unknown field");

    assert!(
        error.to_string().contains("unknown field `memory`"),
        "{error}"
    );
}

#[test]
fn should_map_host_paths_into_a_shared_folder() {
    let unc = ShareMapping {
        host: "/Users/me".into(),
        guest: r"\\Mac\Home".to_owned(),
        separator: '\\',
    };
    let drive = ShareMapping {
        host: "/Users/me".into(),
        guest: r"Z:\".to_owned(),
        separator: '\\',
    };

    assert_eq!(
        unc.to_guest_path(Path::new("/Users/me/repo/target/vm/windows/request.json"))
            .expect("a mapped path"),
        r"\\Mac\Home\repo\target\vm\windows\request.json"
    );
    assert_eq!(
        drive
            .to_guest_path(Path::new("/Users/me/repo"))
            .expect("a mapped path"),
        r"Z:\repo"
    );
    assert_eq!(
        drive
            .to_guest_path(Path::new("/Users/me"))
            .expect("a mapped path"),
        r"Z:\"
    );
}

#[test]
fn should_reject_host_paths_outside_the_shared_folder() {
    let share = ShareMapping {
        host: "/Users/me".into(),
        guest: r"Z:\".to_owned(),
        separator: '\\',
    };
    let error = share
        .to_guest_path(Path::new("/tmp/repo"))
        .expect_err("an outside path");

    assert_eq!(
        error.to_string(),
        "/tmp/repo is outside the shared folder /Users/me"
    );
}

#[test]
fn should_map_host_paths_with_the_guest_separator() {
    let share = ShareMapping {
        host: "/Users/me/repo".into(),
        guest: "/media/psf/repo".to_owned(),
        separator: '/',
    };

    assert_eq!(
        share
            .to_guest_path(Path::new("/Users/me/repo/target/vm/linux/request.json"))
            .expect("a mapped path"),
        "/media/psf/repo/target/vm/linux/request.json"
    );
}

#[test]
fn should_read_the_variables_of_a_machine() {
    let config = VmConfig::parse(&format!(
        "{MACHINE_CONFIG}\n[machines.windows.environment]\nGREY_HACK_PATH = 'C:\\Games\\Grey Hack'\n"
    ))
    .expect("a valid config");

    assert_eq!(
        config
            .machine("windows")
            .expect("the machine")
            .environment
            .get("GREY_HACK_PATH")
            .map(String::as_str),
        Some(r"C:\Games\Grey Hack")
    );
    assert!(
        config
            .machine("linux")
            .expect("the machine")
            .environment
            .is_empty()
    );
}
