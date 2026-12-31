use crate::support::scan::create_scan_world;
use crate::support::scripts::run_on_host;
use crate::support::{read_library, set_library};

#[test]
fn should_hide_weaknesses_from_an_outdated_metaxploit() {
    let (world, _, code) = create_scan_world("0.0.1", "1.0.0");

    let (output, error, _) = run_on_host(&code, world, true);

    assert_eq!(error, None);
    assert!(output.starts_with("**Warning:"), "{output}");
    assert!(output.contains("\n0\n"), "{output}");
    assert!(
        output.contains("No vulnerabilities were found."),
        "{output}"
    );
}

#[test]
fn should_scan_weaknesses_with_a_current_metaxploit() {
    let (world, _, code) = create_scan_world("1.0.0", "1.0.0");
    let expected_count = read_library(&world, world.handle.player(), "/lib/libssh.so")
        .zones
        .len();

    let (output, error, _) = run_on_host(&code, world, true);

    assert_eq!(error, None);
    assert!(
        output.starts_with(&format!("{expected_count}\n")),
        "{output}"
    );
    assert!(output.contains("Unsafe check:"), "{output}");
}

#[test]
fn should_print_a_hidden_zone_warning_despite_the_read_routes_rollback() {
    let (world, _, code) = create_scan_world("1.0.0", "0.9.0");

    let mut outdated_library = read_library(&world, world.handle.player(), "/lib/libssh.so");

    outdated_library.version = "0.8.0".to_owned();
    outdated_library
        .zones
        .iter_mut()
        .find(|zone| zone.hide)
        .unwrap()
        .weaknesses[0]
        .metaxploit_version = "9.9.9".to_owned();
    set_library(
        &world,
        world.handle.player(),
        "/lib/libssh.so",
        &outdated_library,
    );

    let expected_count = read_library(&world, world.handle.player(), "/lib/libssh.so")
        .zones
        .len();

    let (output, error, _) = run_on_host(&code, world, true);

    assert_eq!(error, None);
    assert!(output.contains("**Warning:"), "{output}");
    assert!(output.contains(&format!("{expected_count}\n")), "{output}");
}
