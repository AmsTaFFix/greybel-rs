use greybel_doctor::{CheckId, CheckState, DoctorOptions, Fix};

use crate::support::daemon::FakeDaemonHost;
use crate::support::feed::FeedServer;
use crate::support::{Fixture, ReportAssertion, VERSION};

#[test]
fn should_accept_programs_without_the_download_mark() {
    let fixture = Fixture::new();

    fixture.add_programs();

    let report = fixture
        .create_doctor(fixture.create_options(), FakeDaemonHost::new_absent())
        .check();

    assert_eq!(
        report
            .expect_state(CheckId::ProgramBlock, CheckState::Ok)
            .fix,
        None
    );
}

#[test]
fn should_report_a_newer_release() {
    let fixture = Fixture::new();
    let feed = FeedServer::start("2.0.0");
    let options = DoctorOptions {
        feed: feed.feed(),
        ..fixture.create_options()
    };

    fixture.add_programs();

    let report = fixture
        .create_doctor(options, FakeDaemonHost::new_absent())
        .check();

    assert_eq!(
        report
            .expect_state(CheckId::Release, CheckState::Warning)
            .fix,
        Some(Fix::UpdateGreybel {
            version: "2.0.0".to_owned()
        })
    );
    assert_eq!(report.fixes()[0].id(), "update-greybel");
}

#[test]
fn should_not_report_a_release_to_programs_updated_with_their_editor() {
    let fixture = Fixture::new();
    let feed = FeedServer::start("2.0.0");
    let options = DoctorOptions {
        feed: feed.feed(),
        can_update_greybel: false,
        ..fixture.create_options()
    };

    fixture.add_programs();

    let report = fixture
        .create_doctor(options, FakeDaemonHost::new_absent())
        .check();

    report.expect_state(CheckId::ProgramBlock, CheckState::Ok);
    assert!(report.find(CheckId::Release).is_none(), "{report:#?}");
    assert!(
        report
            .fixes()
            .iter()
            .all(|fix| !matches!(fix, Fix::UpdateGreybel { .. }))
    );
}

#[test]
fn should_report_the_newest_release() {
    let fixture = Fixture::new();
    let feed = FeedServer::start(VERSION);
    let options = DoctorOptions {
        feed: feed.feed(),
        ..fixture.create_options()
    };

    let report = fixture
        .create_doctor(options, FakeDaemonHost::new_absent())
        .check();

    report.expect_state(CheckId::Release, CheckState::Ok);
}

#[test]
fn should_report_an_unreadable_feed_as_unknown() {
    let fixture = Fixture::new();
    let report = fixture
        .create_doctor(fixture.create_options(), FakeDaemonHost::new_absent())
        .check();

    report.expect_state(CheckId::Release, CheckState::Unknown);
}

#[test]
fn should_leave_the_release_of_a_toolchain_to_its_editor() {
    let fixture = Fixture::new();
    let feed = FeedServer::start("2.0.0");
    let options = DoctorOptions {
        feed: feed.feed(),
        program_folder: Some(fixture.path("toolchains/1.0.0")),
        ..fixture.create_options()
    };

    let report = fixture
        .create_doctor(options, FakeDaemonHost::new_absent())
        .check();

    assert!(report.find(CheckId::Release).is_none(), "{report:#?}");
    report.expect_check(CheckId::ProgramBlock);
}

#[cfg(target_os = "macos")]
#[test]
fn should_name_the_commands_that_unblock_greybel_and_its_programs_in_the_store() {
    let fixture = Fixture::new();

    fixture.add_programs();
    fixture.add_toolchain(VERSION);

    for program in [
        "programs/greybel",
        "programs/greybel-runtime",
        "toolchains/1.0.0/greybel-lsp",
    ] {
        let status = std::process::Command::new("xattr")
            .args(["-w", "com.apple.quarantine", "0081;00000000;Safari;"])
            .arg(fixture.path(program))
            .status()
            .expect("xattr runs");

        assert!(status.success());
    }

    let report = fixture
        .create_doctor(fixture.create_options(), FakeDaemonHost::new_absent())
        .check();
    let check = report.expect_state(CheckId::ProgramBlock, CheckState::Warning);

    assert!(
        check.detail.starts_with("greybel, greybel-lsp carry"),
        "{check:#?}"
    );
    assert_eq!(
        check.manual.as_deref(),
        Some(
            format!(
                "xattr -dr com.apple.quarantine \"{}\"; xattr -dr com.apple.quarantine \"{}\"",
                fixture.path("programs").display(),
                fixture.path("toolchains/1.0.0").display()
            )
            .as_str()
        )
    );
    assert_eq!(check.fix, None);
}
