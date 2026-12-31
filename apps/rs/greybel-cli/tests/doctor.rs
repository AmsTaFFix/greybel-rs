use greybel_doctor::{CheckId, CheckState, DoctorReport, Fix};
use greybel_toolchain::ToolchainName;

use crate::support::Project;
use crate::support::release::{
    ReleaseFeedServer, add_companions, copy_greybel, run_doctor, run_doctor_command,
};

#[test]
fn should_print_the_report_as_json() {
    let project = Project::new(&[]);
    let program = copy_greybel(&project);
    let feed = ReleaseFeedServer::start("99.0.0", "the new greybel", None);

    add_companions(&project);

    let (success, output) = run_doctor(&project, &program, &["doctor", "--json"], &feed);
    let report = DoctorReport::read(output.trim()).expect("a report");
    let release = report.find(CheckId::Release).expect("the release check");

    assert!(success, "{output}");
    assert_eq!(release.state, CheckState::Warning);
    assert_eq!(
        release.fix,
        Some(Fix::UpdateGreybel {
            version: "99.0.0".to_owned()
        })
    );
    assert_eq!(
        report.find(CheckId::Daemon).map(|check| check.state),
        Some(CheckState::Ok)
    );
}

#[test]
fn should_name_the_environment_variables_that_set_the_data_folders() {
    let project = Project::new(&[]);
    let program = copy_greybel(&project);
    let feed = ReleaseFeedServer::start("0.0.1", "an old greybel", None);
    let (success, output) = run_doctor(&project, &program, &["doctor", "--json"], &feed);
    let report = DoctorReport::read(output.trim()).expect("a report");
    let check = report
        .find(CheckId::DataFolder)
        .expect("the data-folder check");

    assert!(success, "{output}");
    assert_eq!(
        (check.state, check.detail.clone()),
        (
            CheckState::Ok,
            format!(
                "Greybel can write to the toolchain store {} (GREYBEL_TOOLCHAINS), the daemon folder {} \
                 (GREYBEL_DAEMON_FOLDER) and the worlds folder {} (GREYBEL_WORLDS).",
                project.toolchain_folder().display(),
                project.folder.with_extension("daemon").display(),
                project.path("worlds").display()
            )
        )
    );
}

#[test]
fn should_print_the_report_by_area_with_its_fixes() {
    let project = Project::new(&[]);
    let program = copy_greybel(&project);
    let feed = ReleaseFeedServer::start("0.0.1", "an old greybel", None);

    add_companions(&project);

    let (success, output) = run_doctor(&project, &program, &["doctor"], &feed);

    assert!(success, "{output}");
    assert!(
        output.starts_with("Programs\n  ok       Blocked programs: "),
        "{output}"
    );
    assert!(
        output.contains(
            "  problem  BepInEx: BepInEx, the mod loader the message hook needs, isn't installed.\n           Fix: \
             greybel doctor --fix install-bepinex\n"
        ),
        "{output}"
    );
    assert!(
        output.contains(&format!(
            "  warning  Toolchain: greybel {} isn't installed in ",
            env!("CARGO_PKG_VERSION")
        )),
        "{output}"
    );
    assert!(
        output.ends_with("`greybel doctor --fix` applies the report's 3 fixes.\n"),
        "{output}"
    );
}

#[cfg(unix)]
#[test]
fn should_update_itself_and_run_the_new_doctor_for_the_other_fixes() {
    let project = Project::new(&[]);
    let program = copy_greybel(&project);
    let feed = ReleaseFeedServer::start("99.0.0", "#!/bin/sh\necho \"the new greybel $*\"\n", None);

    add_companions(&project);

    let (success, output) = run_doctor(
        &project,
        &program,
        &["doctor", "--fix", "--yes", "--json"],
        &feed,
    );

    assert!(success, "{output}");
    assert!(
        output.contains("Downloading greybel 99.0.0 from "),
        "{output}"
    );
    assert!(
        output.contains("the new greybel doctor --fix --yes --json --game "),
        "{output}"
    );
    assert!(!output.contains("Installing greybel"), "{output}");
    assert_eq!(
        std::fs::read_to_string(project.toolchain_folder().join("99.0.0/greybel-runtime"))
            .expect("the runtime"),
        "the new greybel-runtime"
    );
    assert!(
        !project.path("greybel-runtime").exists(),
        "the previous programs beside greybel are removed"
    );
}

#[cfg(unix)]
#[test]
fn should_run_the_new_doctor_for_the_report_after_the_update_alone() {
    let project = Project::new(&[]);
    let program = copy_greybel(&project);
    let feed = ReleaseFeedServer::start("99.0.0", "#!/bin/sh\necho \"the new greybel $*\"\n", None);

    add_companions(&project);

    let (success, output) = run_doctor(
        &project,
        &program,
        &["doctor", "--fix", "update-greybel", "--yes"],
        &feed,
    );

    assert!(success, "{output}");
    assert!(
        output.contains("the new greybel doctor --yes --game "),
        "{output}"
    );
}

#[test]
fn should_install_its_toolchain_from_the_release_without_its_programs_beside_it() {
    let project = Project::new(&[]);
    let program = copy_greybel(&project);
    let version = env!("CARGO_PKG_VERSION");
    let feed = ReleaseFeedServer::start(version, "the same greybel", None);

    add_companions(&project);

    let (success, output) = run_doctor(
        &project,
        &program,
        &["doctor", "--fix", "install-toolchain", "--yes"],
        &feed,
    );

    assert!(success, "{output}");
    assert!(
        output.starts_with(&format!(
            "Install greybel {version} in the toolchain store.\n"
        )),
        "{output}"
    );
    assert_eq!(
        std::fs::read_to_string(
            project
                .release_folder()
                .join(format!("greybel-runtime{}", std::env::consts::EXE_SUFFIX))
        )
        .expect("the runtime"),
        "the new greybel-runtime"
    );
    assert!(output.contains("  ok       Toolchain: "), "{output}");
}

#[test]
fn should_refuse_fixes_without_confirmation() {
    let project = Project::new(&[]);
    let program = copy_greybel(&project);
    let feed = ReleaseFeedServer::start("99.0.0", "the new greybel", None);

    let (success, output) = run_doctor(&project, &program, &["doctor", "--fix"], &feed);

    assert!(!success);
    assert!(
        output.contains("Nothing was changed. Pass --yes to apply the fixes without confirmation."),
        "{output}"
    );
    assert_ne!(
        std::fs::read(&program).expect("the program"),
        b"the new greybel"
    );
}

#[test]
fn should_refuse_a_fix_no_check_has() {
    let project = Project::new(&[]);
    let program = copy_greybel(&project);
    let feed = ReleaseFeedServer::start("0.0.1", "an old greybel", None);

    add_companions(&project);

    let (success, output) = run_doctor(
        &project,
        &program,
        &["doctor", "--fix", "update-greybel", "--yes"],
        &feed,
    );

    assert!(!success);
    assert!(
        output.contains("No check has the fix `update-greybel`;"),
        "{output}"
    );
}

#[test]
fn should_name_the_failure_when_its_programs_cannot_be_installed() {
    let project = Project::new(&[("main.src", "print(1)")]);
    let program = copy_greybel(&project);

    add_companions(&project);

    let run = project.run_program(&program, &["execute", "main.src"]);

    assert!(!run.success(), "{run:?}");
    assert!(
        run.stderr().contains(&format!(
            "greybel {}'s programs can't be installed: ",
            ToolchainName::BUILD
        )),
        "{run:?}"
    );
    assert!(
        !project.development_folder().exists(),
        "{:?}",
        project.development_folder()
    );
}

#[test]
fn should_reject_an_archive_with_another_sha256() {
    let project = Project::new(&[]);
    let program = copy_greybel(&project);
    let feed = ReleaseFeedServer::start("99.0.0", "a changed greybel", Some(&"0".repeat(64)));

    add_companions(&project);

    let (success, output) = run_doctor(
        &project,
        &program,
        &["doctor", "--fix", "update-greybel", "--yes"],
        &feed,
    );

    assert!(!success);
    assert!(output.contains("failed its checksum check"), "{output}");
    assert_ne!(
        std::fs::read(&program).expect("the program"),
        b"a changed greybel"
    );
}

#[test]
fn should_report_a_development_build_without_release_fixes() {
    let project = Project::new(&[]);
    let program = copy_greybel(&project);
    let feed = ReleaseFeedServer::start("99.0.0", "the new greybel", None);

    add_companions(&project);

    let (success, output) = run_doctor_command(
        &project,
        std::process::Command::new(&program),
        &["doctor", "--json"],
        &feed,
    );
    let report = DoctorReport::read(output.trim()).expect("a report");
    let release = report.find(CheckId::Release).expect("the release check");
    let toolchain = report
        .find(CheckId::Toolchain)
        .expect("the toolchain check");

    assert!(success, "{output}");
    assert_eq!(
        (release.state, release.fix.as_ref()),
        (CheckState::Ok, None)
    );
    assert!(
        release
            .detail
            .contains(&format!("development build {}", ToolchainName::BUILD)),
        "{release:?}"
    );
    assert_eq!(toolchain.fix, None);
    assert!(
        toolchain
            .manual
            .as_deref()
            .is_some_and(|manual| manual.contains(ToolchainName::BUILD_COMMAND)),
        "{toolchain:?}"
    );
}

#[test]
fn should_parse_the_regrouped_commands_only() {
    let project = Project::new(&[]);

    for arguments in [
        &["update"][..],
        &["setup", "status"],
        &["ps"],
        &["stop", "1"],
        &["toolchain", "list"],
    ] {
        let run = project.run(arguments, "");

        assert_eq!(run.code(), Some(2), "{arguments:?}: {run:?}");
        assert!(
            run.stderr().contains("unrecognized subcommand"),
            "{arguments:?}: {run:?}"
        );
    }

    for arguments in [
        &["doctor", "--help"][..],
        &["game", "status", "--help"],
        &["daemon", "tasks", "--help"],
        &["daemon", "kill", "--help"],
        &["daemon", "toolchain", "list", "--help"],
    ] {
        let run = project.run(arguments, "");

        assert!(run.success(), "{arguments:?}: {run:?}");
    }
}
