use greybel_doctor::{CheckId, CheckState, DoctorOptions, Fix};
use greyhack_setup::Feature;
use greyhack_setup::hook::MessageHook;

use crate::support::daemon::FakeDaemonHost;
use crate::support::{Fixture, ReportAssertion, apply_fix};

#[test]
fn should_install_bepinex_and_the_hook_in_a_game_without_them() {
    let fixture = Fixture::new();
    let doctor = fixture.create_doctor(fixture.create_options(), FakeDaemonHost::new_absent());
    let report = doctor.check();

    report.expect_state(CheckId::Game, CheckState::Ok);
    assert_eq!(
        report
            .expect_state(CheckId::BepInEx, CheckState::Problem)
            .fix,
        Some(Fix::InstallBepInEx { major: 5 })
    );
    assert_eq!(
        report.expect_state(CheckId::Hook, CheckState::Problem).fix,
        Some(Fix::InstallHook {
            version: MessageHook::VERSION.to_owned()
        })
    );

    apply_fix(&doctor, CheckId::BepInEx).expect_state(CheckId::BepInEx, CheckState::Ok);

    let report = apply_fix(&doctor, CheckId::Hook);

    report.expect_state(CheckId::Hook, CheckState::Ok);
    assert!(
        fixture
            .path("game/BepInEx/plugins/GreyHackMessageHook5.dll")
            .is_file()
    );
}

#[test]
fn should_name_the_steam_launch_option_it_cannot_read() {
    let fixture = Fixture::new();

    fixture.write("game/BepInEx/core/BepInEx.dll", "");

    let report = fixture
        .create_doctor(fixture.create_options(), FakeDaemonHost::new_absent())
        .check();
    let check = report.expect_state(CheckId::LaunchOption, CheckState::Unknown);

    assert!(
        check
            .manual
            .as_deref()
            .is_some_and(|manual| manual.ends_with("run_bepinex.sh\" %command%")),
        "{check:#?}"
    );
}

#[test]
fn should_remove_the_duplicate_steam_library() {
    let fixture = Fixture::new();

    fixture
        .write("game/BepInEx/core/BepInEx.dll", "")
        .write("game/libsteam_api.dylib", "");

    let doctor = fixture.create_doctor(fixture.create_options(), FakeDaemonHost::new_absent());

    doctor
        .check()
        .expect_state(CheckId::SteamApi, CheckState::Problem);
    apply_fix(&doctor, CheckId::SteamApi).expect_state(CheckId::SteamApi, CheckState::Ok);
    assert!(!fixture.path("game/libsteam_api.dylib").exists());
}

#[test]
fn should_enable_the_terminal_extension() {
    let fixture = Fixture::new();

    fixture.write(
        "game/BepInEx/config/GreyHackMessageHook.cfg",
        "[General]\n\nPort = 7000\nFeatures = \n",
    );

    let doctor = fixture.create_doctor(fixture.create_options(), FakeDaemonHost::new_absent());

    assert_eq!(
        doctor
            .check()
            .expect_state(CheckId::Features, CheckState::Warning)
            .fix,
        Some(Fix::SetFeatures {
            features: vec![Feature::TerminalExtension]
        })
    );
    apply_fix(&doctor, CheckId::Features).expect_state(CheckId::Features, CheckState::Ok);
    assert!(
        std::fs::read_to_string(fixture.path("game/BepInEx/config/GreyHackMessageHook.cfg"))
            .expect("the settings")
            .contains("Port = 7000\nFeatures = terminal-extension\n")
    );
}

#[test]
fn should_name_the_game_folder_setting_without_a_game() {
    let fixture = Fixture::new();
    let options = DoctorOptions {
        game: Some(fixture.path("programs")),
        ..fixture.create_options()
    };
    let report = fixture
        .create_doctor(options, FakeDaemonHost::new_absent())
        .check();

    report.expect_state(CheckId::Game, CheckState::Problem);
    assert!(report.find(CheckId::HookConnection).is_none());
}

#[test]
fn should_report_the_hook_of_another_version() {
    let fixture = Fixture::new();
    let hook = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../greyhack-setup/tests/fixtures/hook-1.2.6.dll"
    ))
    .expect("the old hook");

    fixture.write("game/BepInEx/core/BepInEx.dll", "");
    std::fs::create_dir_all(fixture.path("game/BepInEx/plugins")).expect("the plugins");
    std::fs::write(
        fixture.path("game/BepInEx/plugins/GreyHackMessageHook5.dll"),
        hook,
    )
    .expect("the hook");

    let doctor = fixture.create_doctor(fixture.create_options(), FakeDaemonHost::new_absent());
    let check = doctor.check();
    let check = check.expect_state(CheckId::Hook, CheckState::Warning);

    assert!(
        check
            .detail
            .starts_with("The message hook is version 1.2.6,"),
        "{check:#?}"
    );
    apply_fix(&doctor, CheckId::Hook).expect_state(CheckId::Hook, CheckState::Ok);
}
