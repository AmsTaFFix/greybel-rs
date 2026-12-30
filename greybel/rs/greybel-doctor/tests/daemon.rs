use std::io::{BufRead as _, BufReader};
use std::process::{Command, Stdio};

use greybel_daemon_server::DaemonAccess;
use greybel_doctor::{
    CheckId, CheckState, DaemonState, Doctor, DoctorError, Fix, LocalDaemonHost, TaskPolicy,
};
use greybel_test_support::TempFolder;
use greybel_test_support::examples::ExampleFolder;
use greybel_test_support::port::PortProbe;

use crate::support::daemon::{FakeDaemonHost, MAJOR};
use crate::support::{Fixture, ReportAssertion, VERSION, apply_fix};

#[test]
fn should_accept_an_absent_daemon_that_starts_on_demand() {
    let fixture = Fixture::new();
    let report = fixture
        .create_doctor(fixture.create_options(), FakeDaemonHost::new_absent())
        .check();

    report.expect_state(CheckId::Daemon, CheckState::Ok);
    assert!(report.find(CheckId::DaemonVersion).is_none());
}

#[test]
fn should_update_an_older_daemon() {
    let fixture = Fixture::new();
    let doctor = fixture.create_doctor(
        fixture.create_options(),
        FakeDaemonHost::with_version("0.9.0", &[MAJOR], &[]),
    );

    assert_eq!(
        doctor
            .check()
            .expect_state(CheckId::DaemonVersion, CheckState::Warning)
            .fix,
        Some(Fix::UpdateDaemon {
            version: VERSION.to_owned()
        })
    );
    apply_fix(&doctor, CheckId::DaemonVersion).expect_state(CheckId::DaemonVersion, CheckState::Ok);
}

#[test]
fn should_report_a_daemon_of_another_protocol_major_as_a_problem() {
    let fixture = Fixture::new();
    let doctor = fixture.create_doctor(
        fixture.create_options(),
        FakeDaemonHost::with_version("0.9.0", &[MAJOR + 1], &[]),
    );

    doctor
        .check()
        .expect_state(CheckId::DaemonVersion, CheckState::Problem);
    apply_fix(&doctor, CheckId::DaemonVersion).expect_state(CheckId::DaemonVersion, CheckState::Ok);
}

#[test]
fn should_update_a_daemon_with_an_older_duplex_core() {
    let fixture = Fixture::new();
    let doctor = fixture.create_doctor(
        fixture.create_options(),
        FakeDaemonHost::with_failure_state(DaemonState::OlderCore {
            pid: 4242,
            version: "0.9.0".to_owned(),
        }),
    );
    let report = doctor.check();

    report.expect_state(CheckId::Daemon, CheckState::Ok);
    assert_eq!(
        report
            .expect_state(CheckId::DaemonVersion, CheckState::Problem)
            .fix,
        Some(Fix::UpdateDaemon {
            version: VERSION.to_owned()
        })
    );
    apply_fix(&doctor, CheckId::DaemonVersion).expect_state(CheckId::DaemonVersion, CheckState::Ok);
}

#[test]
fn should_name_the_manual_step_for_a_newer_incompatible_daemon() {
    let fixture = Fixture::new();
    let report = fixture
        .create_doctor(
            fixture.create_options(),
            FakeDaemonHost::with_version("9.0.0", &[MAJOR + 1], &[]),
        )
        .check();
    let check = report.expect_state(CheckId::DaemonVersion, CheckState::Problem);

    assert_eq!(check.fix, None);
    assert!(check.manual.is_some());
}

#[test]
fn should_stop_running_tasks_only_when_asked() {
    let fixture = Fixture::new();
    let doctor = fixture.create_doctor(
        fixture.create_options(),
        FakeDaemonHost::with_version("0.9.0", &[MAJOR], &["a build"]),
    );
    let fix = Fix::UpdateDaemon {
        version: VERSION.to_owned(),
    };

    assert!(matches!(
        doctor.apply(&fix, TaskPolicy::Retain, &mut |_| {}),
        Err(DoctorError::DaemonBusy(_))
    ));
    doctor
        .apply(&fix, TaskPolicy::Stop, &mut |_| {})
        .expect("the update stops the tasks");
    doctor
        .check()
        .expect_state(CheckId::DaemonVersion, CheckState::Ok);
}

#[test]
fn should_offer_to_stop_a_daemon_that_stopped_responding_or_accepting_connections() {
    for (state, detail) in [
        (
            DaemonState::Stuck { pid: 4242 },
            "greybel-daemon (PID 4242) on port 1 stopped responding.",
        ),
        (
            DaemonState::ClosedPort { pid: 4242 },
            "greybel-daemon (PID 4242) runs but doesn't accept connections on port 1.",
        ),
    ] {
        let fixture = Fixture::new();
        let doctor = fixture.create_doctor(
            fixture.create_options(),
            FakeDaemonHost::with_failure_state(state),
        );
        let report = doctor.check();
        let check = report.expect_state(CheckId::Daemon, CheckState::Problem);

        assert_eq!(
            (check.detail.as_str(), &check.fix),
            (detail, &Some(Fix::StopDaemon { pid: 4242 }))
        );
        apply_fix(&doctor, CheckId::Daemon).expect_state(CheckId::Daemon, CheckState::Ok);
    }
}

#[test]
fn should_kill_a_daemon_that_stopped_responding_only_while_it_has_its_run_lock() {
    let folder = TempFolder::new("greybel-doctor-stuck", std::iter::empty::<(&str, &str)>());
    let access = DaemonAccess {
        port: PortProbe::find(),
        token_file: folder.path().join("daemon.token"),
    };
    let mut daemon = Command::new(
        ExampleFolder::instance()
            .folder()
            .join(format!("example-daemon{}", std::env::consts::EXE_SUFFIX)),
    )
    .args(["--port", &access.port.to_string(), "--idle-timeout", "0"])
    .arg("--token-file")
    .arg(&access.token_file)
    .env("GREYBEL_TEST_DAEMON_BLOCK", "loop")
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .expect("the daemon starts");
    let mut port = String::new();

    BufReader::new(daemon.stdout.take().expect("the daemon's output"))
        .read_line(&mut port)
        .expect("reads the daemon's port");

    let fixture = Fixture::new();
    let doctor = Doctor::new(fixture.create_options()).with_daemon(LocalDaemonHost::new(access));
    let other_pid = doctor.apply(&Fix::StopDaemon { pid: 1 }, TaskPolicy::Retain, &mut |_| {});
    let fix = doctor
        .check()
        .expect_state(CheckId::Daemon, CheckState::Problem)
        .fix
        .clone();

    doctor
        .apply(
            fix.as_ref().expect("the stop-daemon fix"),
            TaskPolicy::Retain,
            &mut |_| {},
        )
        .expect("kills the daemon");

    let status = daemon.wait().expect("the daemon ends");

    assert!(matches!(other_pid, Err(DoctorError::Daemon(_))));
    assert_eq!(fix, Some(Fix::StopDaemon { pid: daemon.id() }));
    assert!(!status.success());
    doctor.check().expect_state(CheckId::Daemon, CheckState::Ok);
}
