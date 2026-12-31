use std::path::{Path, PathBuf};
use std::process::Command;

use greybel_toolchain::{ReleaseArchive, ToolchainName};

use crate::support::release::ReleaseFeedServer;
use crate::support::{ProgramFolder, Project};

#[test]
fn should_install_list_and_remove_a_version_through_the_daemon() {
    let project = Project::new(&[]);
    let feed = ReleaseFeedServer::start("99.0.0", "greybel 99", None);
    let run = |arguments: &[&str]| project.run_with_release_feed(arguments, &feed.url);
    let install = run(&["daemon", "toolchain", "install", "99.0.0"]);
    let list = run(&["daemon", "toolchain", "list"]);
    let path = run(&[
        "daemon",
        "toolchain",
        "path",
        "98.0.0",
        "--requirement",
        ">=98",
    ]);
    let program = std::fs::read_to_string(path.stdout().trim()).unwrap_or_default();
    let remove = run(&["daemon", "toolchain", "remove", "99.0.0"]);
    let list_after_remove = run(&["daemon", "toolchain", "list"]);

    assert!(
        install.success()
            && install
                .stdout()
                .starts_with("greybel 99.0.0 is installed in "),
        "{install:?}"
    );
    assert!(list.stdout().starts_with("99.0.0  "), "{list:?}");
    assert_eq!(list.stdout().lines().count(), 2, "{list:?}");
    assert_eq!(program, "greybel 99");
    assert!(remove.success(), "{remove:?}");
    assert!(
        list_after_remove
            .stdout()
            .starts_with(&format!("{}  ", ToolchainName::BUILD)),
        "{list_after_remove:?}"
    );
    assert!(!project.toolchain_folder().join("99.0.0").exists());
}

#[test]
fn should_refuse_a_version_the_feed_does_not_have() {
    let project = Project::new(&[]);
    let feed = ReleaseFeedServer::start("99.0.0", "greybel 99", None);
    let install =
        project.run_with_release_feed(&["daemon", "toolchain", "install", "98.0.0"], &feed.url);

    assert!(
        !install.success() && install.stderr().contains("98.0.0/release.json"),
        "{install:?}"
    );
}

#[test]
fn should_install_its_programs_in_the_store_and_start_the_daemon_from_there() {
    let project = Project::new(&[("main.src", "print(\"stored\")")]);
    let run = project.run(&["execute", "main.src"], "");
    let daemon = project.read_daemon_info();
    let canonicalize = |path: &Path| std::fs::canonicalize(path).expect("the path exists");

    assert!(run.success(), "{run:?}");
    assert_eq!(run.stdout(), "stored\n");
    assert!(
        project
            .development_folder()
            .starts_with(project.toolchain_folder().join("dev")),
        "{:?}",
        project.development_folder()
    );
    assert_eq!(
        ReleaseArchive::find_absent_programs(&project.development_folder()),
        Vec::<PathBuf>::new()
    );
    assert_eq!(
        canonicalize(Path::new(&daemon.program_path)),
        canonicalize(&ReleaseArchive::resolve_program_path(
            &project.development_folder(),
            "greybel-daemon"
        ))
    );
}

#[test]
fn should_share_its_development_folder_with_the_requests_of_vs_code() {
    let project = Project::new(&[("main.src", "print(1)")]);
    let run = project.run(&["execute", "main.src"], "");
    let path = project.run(&["daemon", "toolchain", "path", ToolchainName::BUILD], "");
    let list = project.run(&["daemon", "toolchain", "list"], "");

    assert!(run.success(), "{run:?}");
    assert_eq!(
        Path::new(path.stdout().trim()),
        project.development_folder().join(ReleaseArchive::PROGRAM)
    );
    assert_eq!(
        list.stdout().lines().collect::<Vec<_>>(),
        [format!(
            "{}  {}",
            ToolchainName::BUILD,
            project.development_folder().display()
        )],
        "{list:?}"
    );
}

#[test]
fn should_download_its_programs_when_one_beside_it_is_missing() {
    let project = Project::new(&[("main.src", "print(\"downloaded\")")]);
    let program = copy_programs(&project, &["greybel-lsp"]);
    let feed = ReleaseFeedServer::start_with_programs(env!("CARGO_PKG_VERSION"));
    let mut command = Project::create_release_command(&program);

    command
        .env("GREYBEL_OWN_WORLD", "true")
        .env("GREYBEL_TEST_RELEASE_FEED", &feed.url);

    let run = project.run_command(command, &["execute", "main.src"], "");
    let archive_folder = program.parent().expect("greybel's folder");

    assert!(run.success(), "{run:?}");
    assert_eq!(run.stdout(), "downloaded\n");
    assert!(ReleaseArchive::find_absent_programs(&project.release_folder()).is_empty());
    assert!(
        !ReleaseArchive::resolve_program_path(archive_folder, "greybel-lsp").exists(),
        "the download goes to the store only"
    );
}

/// greybel 0.2.0's update replaced only `greybel`, so the programs beside it are of another version.
#[cfg(unix)]
#[test]
fn should_download_its_programs_when_the_ones_beside_it_are_another_version() {
    let project = Project::new(&[("main.src", "print(\"updated\")")]);
    let program = copy_programs(&project, &[]);
    let feed = ReleaseFeedServer::start_with_programs(env!("CARGO_PKG_VERSION"));
    let runtime = project.path("greybel-runtime");
    let stale_runtime = "#!/bin/sh\necho \"greybel-runtime 0.1.0\"\n";

    std::fs::remove_file(&runtime).expect("removes the runtime");
    std::fs::write(&runtime, stale_runtime).expect("writes the previous runtime");

    let mut command = Project::create_release_command(&program);

    command
        .env("GREYBEL_OWN_WORLD", "true")
        .env("GREYBEL_TEST_RELEASE_FEED", &feed.url);

    let run = project.run_command(command, &["execute", "main.src"], "");

    assert!(run.success(), "{run:?}");
    assert_eq!(run.stdout(), "updated\n");
    assert_eq!(
        std::fs::read(project.release_folder().join("greybel-runtime")).expect("the runtime"),
        std::fs::read(ReleaseArchive::resolve_program_path(
            ProgramFolder::path(),
            "greybel-runtime"
        ))
        .expect("the built runtime")
    );
}

#[test]
fn should_refuse_to_download_a_development_build_when_a_program_beside_it_is_missing() {
    let project = Project::new(&[("main.src", "print(1)")]);
    let program = copy_programs(&project, &["greybel-lsp"]);
    let feed = ReleaseFeedServer::start_with_programs(ToolchainName::BUILD);
    let mut command = Command::new(&program);

    command
        .env("GREYBEL_OWN_WORLD", "true")
        .env("GREYBEL_TEST_RELEASE_FEED", &feed.url);

    let run = project.run_command(command, &["execute", "main.src"], "");

    assert!(!run.success(), "{run:?}");
    assert!(
        run.stderr().contains(ToolchainName::BUILD_COMMAND),
        "{run:?}"
    );
    assert!(!project.development_folder().exists());
}

#[test]
fn should_install_its_programs_once_when_commands_start_at_the_same_time() {
    let project = Project::new(&[("main.src", "print(\"concurrent\")")]);
    let runs: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| project.run(&["execute", "main.src"], "")))
            .collect();

        threads
            .into_iter()
            .map(|thread| thread.join().expect("the command ends"))
            .collect()
    });
    let downloads = std::fs::read_dir(project.toolchain_folder().join(".downloads"))
        .map(Iterator::count)
        .unwrap_or_default();

    for run in &runs {
        assert!(run.success(), "{run:?}");
        assert_eq!(run.stdout(), "concurrent\n");
    }

    assert_eq!(downloads, 0);
    assert!(ReleaseArchive::find_absent_programs(&project.development_folder()).is_empty());
}

fn copy_programs(project: &Project, absent: &[&str]) -> PathBuf {
    let folder = ProgramFolder::path();

    for name in ReleaseArchive::PROGRAMS {
        if !absent.contains(&name) {
            std::fs::copy(
                ReleaseArchive::resolve_program_path(folder, name),
                ReleaseArchive::resolve_program_path(&project.folder, name),
            )
            .expect("copies the program");
        }
    }

    ReleaseArchive::resolve_program_path(&project.folder, "greybel")
}
