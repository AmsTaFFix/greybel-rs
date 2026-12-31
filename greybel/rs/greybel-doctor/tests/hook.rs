use greybel_doctor::{CheckId, CheckState, DoctorOptions, HookPort};
use greybel_test_support::game::message_hook::MockMessageHook;
use greyhack_message_hook_client::protocol::PLUGIN_VERSION;

use crate::support::daemon::FakeDaemonHost;
use crate::support::{Fixture, ReportAssertion};

fn check_hook(port: u16) -> greybel_doctor::Check {
    let fixture = Fixture::new();
    let options = DoctorOptions {
        hook_port: Some(HookPort {
            port,
            origin: "the test's port".to_owned(),
        }),
        ..fixture.create_options()
    };

    fixture
        .create_doctor(options, FakeDaemonHost::new_absent())
        .check()
        .expect_check(CheckId::HookConnection)
        .clone()
}

#[test]
fn should_accept_a_hook_that_responds_on_the_port_of_the_game_folder() {
    let hook = MockMessageHook::with_status(PLUGIN_VERSION, true, None);
    let fixture = Fixture::new();

    fixture.write(
        "game/BepInEx/config/GreyHackMessageHook.cfg",
        &format!(
            "[General]\n\nPort = {}\nFeatures = terminal-extension\n",
            hook.port
        ),
    );

    let options = DoctorOptions {
        hook_port: None,
        ..fixture.create_options()
    };
    let report = fixture
        .create_doctor(options, FakeDaemonHost::new_absent())
        .check();
    let check = report.expect_state(CheckId::HookConnection, CheckState::Ok);

    assert_eq!(
        check.detail,
        format!(
            "The message hook responds on port {} (the port of the game folder's hook settings) in Grey Hack 0.9.",
            hook.port
        )
    );
}

#[test]
fn should_warn_that_the_responding_game_is_not_the_inspected_one() {
    let hook = MockMessageHook::with_status(PLUGIN_VERSION, true, None);
    let check = check_hook(hook.port);

    assert_eq!(check.state, CheckState::Warning, "{check:#?}");
    assert!(
        check.detail.starts_with(&format!(
            "The message hook responds on port {} (the test's port) in Grey Hack 0.9. Grey Hack in ",
            hook.port
        )),
        "{check:#?}"
    );
    assert!(
        check
            .detail
            .ends_with(" isn't running, so the game that responds is another installation than the one the checks above describe."),
        "{check:#?}"
    );
    assert!(
        check
            .manual
            .as_deref()
            .is_some_and(|manual| manual.contains("`--game`")),
        "{check:#?}"
    );
}

#[test]
fn should_warn_about_a_hook_of_another_version() {
    let hook = MockMessageHook::with_status("0.0.1", true, None);
    let check = check_hook(hook.port);

    assert_eq!(check.state, CheckState::Warning, "{check:#?}");
    assert!(check.manual.is_some());
}

#[test]
fn should_report_a_closed_game_as_unknown() {
    let fixture = Fixture::new();
    let report = fixture
        .create_doctor(fixture.create_options(), FakeDaemonHost::new_absent())
        .check();
    let check = report.expect_state(CheckId::HookConnection, CheckState::Unknown);

    assert_eq!(
        check.manual.as_deref(),
        Some("Start Grey Hack with BepInEx to run programs in the game.")
    );
}
