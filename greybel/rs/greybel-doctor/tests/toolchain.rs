use greybel_doctor::{CheckId, CheckState, DoctorOptions, Fix};
use greybel_toolchain::ToolchainName;

use crate::support::daemon::{FakeDaemonHost, MAJOR};
use crate::support::feed::FeedServer;
use crate::support::{Fixture, ReportAssertion, VERSION, apply_fix};

#[cfg(unix)]
#[test]
fn should_install_the_toolchain_from_the_programs_of_its_version_beside_greybel() {
    let fixture = Fixture::new();

    fixture.add_version_programs(VERSION);

    let doctor = fixture.create_doctor(fixture.create_options(), FakeDaemonHost::new_absent());
    let check = doctor
        .check()
        .expect_state(CheckId::Toolchain, CheckState::Warning)
        .clone();
    let report = apply_fix(&doctor, CheckId::Toolchain);

    assert!(
        check
            .detail
            .contains("where greybel, VS Code and the daemon start its programs"),
        "{}",
        check.detail
    );
    assert_eq!(
        check.fix,
        Some(Fix::InstallToolchain {
            version: VERSION.to_owned()
        })
    );
    report.expect_state(CheckId::Toolchain, CheckState::Ok);
    assert_eq!(
        std::fs::read_to_string(fixture.path("toolchains/1.0.0/greybel-runtime"))
            .expect("reads the runtime"),
        std::fs::read_to_string(fixture.path("programs/greybel-runtime"))
            .expect("reads the runtime beside greybel")
    );
}

#[test]
fn should_reinstall_a_toolchain_that_lacks_a_program() {
    let fixture = Fixture::new();
    let feed = FeedServer::start(VERSION);
    let doctor = fixture.create_doctor(
        DoctorOptions {
            feed: feed.feed(),
            ..fixture.create_options()
        },
        FakeDaemonHost::new_absent(),
    );

    fixture.add_toolchain(VERSION);
    std::fs::remove_file(fixture.path(&format!(
        "toolchains/1.0.0/greybel-lsp{}",
        std::env::consts::EXE_SUFFIX
    )))
    .expect("removes a program");

    let check = doctor
        .check()
        .expect_state(CheckId::Toolchain, CheckState::Problem)
        .clone();
    let report = apply_fix(&doctor, CheckId::Toolchain);

    assert!(
        check.detail.ends_with(&format!(
            "lacks greybel-lsp{}.",
            std::env::consts::EXE_SUFFIX
        )),
        "{}",
        check.detail
    );
    report.expect_state(CheckId::Toolchain, CheckState::Ok);
}

#[test]
fn should_install_the_toolchain_of_this_greybel() {
    let fixture = Fixture::new();
    let feed = FeedServer::start(VERSION);
    let doctor = fixture.create_doctor(
        DoctorOptions {
            program_folder: None,
            feed: feed.feed(),
            ..fixture.create_options()
        },
        FakeDaemonHost::new_absent(),
    );

    assert_eq!(
        doctor
            .check()
            .expect_state(CheckId::Toolchain, CheckState::Warning)
            .fix,
        Some(Fix::InstallToolchain {
            version: VERSION.to_owned()
        })
    );

    let report = apply_fix(&doctor, CheckId::Toolchain);

    report.expect_state(CheckId::Toolchain, CheckState::Ok);
    assert!(
        fixture
            .path(&format!(
                "toolchains/1.0.0/greybel{}",
                std::env::consts::EXE_SUFFIX
            ))
            .is_file()
    );
}

#[test]
fn should_install_the_newest_toolchain_outside_an_installation() {
    let fixture = Fixture::new();
    let feed = FeedServer::start("2.0.0");
    let doctor = fixture.create_doctor(
        DoctorOptions {
            version: None,
            program_folder: None,
            feed: feed.feed(),
            ..fixture.create_options()
        },
        FakeDaemonHost::new_absent(),
    );
    let report = doctor.check();

    assert!(report.find(CheckId::ProgramBlock).is_none(), "{report:#?}");
    assert_eq!(
        report.expect_check(CheckId::Toolchain).fix,
        Some(Fix::InstallToolchain {
            version: "2.0.0".to_owned()
        })
    );
    apply_fix(&doctor, CheckId::Toolchain).expect_state(CheckId::Toolchain, CheckState::Ok);
}

#[test]
fn should_report_a_development_build_without_the_feed_or_a_download() {
    let fixture = Fixture::new();
    let feed = FeedServer::start("9.0.0");
    let doctor = fixture.create_doctor(
        DoctorOptions {
            version: Some("dev/main".to_owned()),
            feed: feed.feed(),
            ..fixture.create_options()
        },
        FakeDaemonHost::with_version("1.0.0", &[MAJOR], &[]),
    );

    fixture.add_programs();

    let report = doctor.check();
    let release = report.expect_state(CheckId::Release, CheckState::Ok);
    let toolchain = report.expect_state(CheckId::Toolchain, CheckState::Warning);
    let daemon = report.expect_state(CheckId::DaemonVersion, CheckState::Ok);

    assert!(
        release.detail.contains("development build dev/main"),
        "{}",
        release.detail
    );
    assert_eq!((release.fix.as_ref(), toolchain.fix.as_ref()), (None, None));
    assert!(
        toolchain
            .manual
            .as_deref()
            .is_some_and(|manual| manual.contains(ToolchainName::BUILD_COMMAND)),
        "{toolchain:?}"
    );
    assert!(daemon.fix.is_none(), "{daemon:?}");
    assert_eq!(feed.count_requests(), 0);
}

#[test]
fn should_find_an_installed_development_build_and_treat_its_folder_as_the_store() {
    let fixture = Fixture::new();
    let doctor = fixture.create_doctor(
        DoctorOptions {
            version: Some("dev/main".to_owned()),
            program_folder: Some(fixture.path("toolchains/dev/main")),
            ..fixture.create_options()
        },
        FakeDaemonHost::new_absent(),
    );

    fixture.add_toolchain("dev/main");

    let report = doctor.check();
    let toolchain = report.expect_state(CheckId::Toolchain, CheckState::Ok);

    assert!(
        toolchain
            .detail
            .contains(&fixture.path("toolchains/dev/main").display().to_string()),
        "{}",
        toolchain.detail
    );
    assert!(report.find(CheckId::Release).is_none(), "{report:?}");
}
