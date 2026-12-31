use std::time::{Duration, SystemTime, UNIX_EPOCH};

use greybel_toolchain::{ReleaseArchive, ToolchainError};

use crate::support::feed::{FeedRelease, FeedServer};
use crate::support::index::ToolchainIndexFile;
use crate::support::programs::ProgramFolder;
use crate::support::version_folder::VersionFolder;

#[test]
fn should_install_versions_side_by_side_and_list_them_newest_first() {
    let feed = FeedServer::start(&[FeedRelease::OLD, FeedRelease::NEW]);
    let store = feed.create_store("side-by-side");

    store.install("0.3.0").expect("installs 0.3.0");
    store.install("0.4.1").expect("installs 0.4.1");

    let versions: Vec<String> = store
        .list()
        .into_iter()
        .map(|toolchain| toolchain.version)
        .collect();
    let programs = [
        std::fs::read_to_string(FeedServer::resolve_program_path(&store, "0.3.0"))
            .expect("reads 0.3.0"),
        std::fs::read_to_string(FeedServer::resolve_program_path(&store, "0.4.1"))
            .expect("reads 0.4.1"),
    ];

    assert_eq!(
        (versions, programs),
        (
            vec!["0.4.1".to_owned(), "0.3.0".to_owned()],
            ["greybel 0.3.0".to_owned(), "greybel 0.4.1".to_owned()]
        )
    );
}

#[test]
fn should_use_an_installed_version_that_meets_the_requirement_instead_of_installing() {
    let feed = FeedServer::start(&[FeedRelease::OLD, FeedRelease::NEW]);
    let store = feed.create_store("requirement");

    store.install("0.4.1").expect("installs 0.4.1");

    let compatible = store
        .find_or_install("0.4.0", Some("^0.4"))
        .expect("finds a version");
    let installed_toolchain = store
        .find_or_install("0.3.0", Some("^0.3"))
        .expect("installs 0.3.0");

    assert_eq!(
        (
            compatible.version.as_str(),
            installed_toolchain.version.as_str()
        ),
        ("0.4.1", "0.3.0")
    );
}

#[test]
fn should_refuse_an_archive_whose_checksum_differs() {
    let feed = FeedServer::start(&[FeedRelease {
        sha256: Some("0000000000000000000000000000000000000000000000000000000000000000"),
        ..FeedRelease::NEW
    }]);
    let store = feed.create_store("checksum");
    let failure = store.install("0.4.1");

    assert!(
        matches!(failure, Err(ToolchainError::Download(_))),
        "{failure:?}"
    );
    assert!(store.list().is_empty());
}

#[test]
fn should_install_the_latest_release_of_a_feed_without_release_descriptions() {
    let feed = FeedServer::start(&[FeedRelease {
        has_manifest: false,
        ..FeedRelease::NEW
    }]);
    let store = feed.create_store("latest");
    let toolchain = store.install("0.4.1").expect("installs 0.4.1");
    let absent = feed.create_store("absent").install("0.3.0");

    assert_eq!(toolchain.version, "0.4.1");
    assert!(
        matches!(absent, Err(ToolchainError::Download(_))),
        "{absent:?}"
    );
}

#[test]
fn should_prune_idle_versions_except_the_newest_and_the_exceptions() {
    let feed = FeedServer::start(&[
        FeedRelease::OLD,
        FeedRelease {
            version: "0.3.5",
            program: "greybel 0.3.5",
            ..FeedRelease::OLD
        },
        FeedRelease::NEW,
    ]);
    let store = feed.create_store("unused");

    for version in ["0.3.0", "0.3.5", "0.4.1"] {
        store.install(version).expect("installs the version");
    }

    ToolchainIndexFile::from_store(&store).write_hour_old_index(&["0.3.0", "0.3.5", "0.4.1"]);

    let removals = store.prune(Duration::from_secs(60), &["0.3.5".to_owned()]);
    let versions: Vec<String> = store
        .list()
        .into_iter()
        .map(|toolchain| toolchain.version)
        .collect();

    assert_eq!(
        (removals, versions),
        (
            vec!["0.3.0".to_owned()],
            vec!["0.4.1".to_owned(), "0.3.5".to_owned()]
        )
    );
}

#[test]
fn should_remove_no_version_a_program_of_it_runs_from() {
    let feed = FeedServer::start(&[FeedRelease::OLD, FeedRelease::NEW]);
    let store = feed.create_store("unused");

    for version in ["0.3.0", "0.4.1"] {
        store.install(version).expect("installs the version");
    }

    ToolchainIndexFile::from_store(&store).write_hour_old_index(&["0.3.0", "0.4.1"]);

    let lease = store.acquire_lease("0.3.0").expect("leases the version");
    let prune_result = store.prune(Duration::from_secs(60), &[]);
    let removal = store.remove("0.3.0");

    drop(lease);

    assert!(prune_result.is_empty(), "{prune_result:?}");
    assert!(
        matches!(removal, Err(ToolchainError::InUse { .. })),
        "{removal:?}"
    );
    assert_eq!(
        store.prune(Duration::from_secs(60), &[]),
        vec!["0.3.0".to_owned()]
    );
}

#[test]
fn should_refuse_a_version_that_is_not_a_version() {
    let feed = FeedServer::start(&[FeedRelease::NEW]);
    let failure = feed.create_store("invalid").install("../0.4.1");

    assert!(
        matches!(failure, Err(ToolchainError::InvalidVersion { .. })),
        "{failure:?}"
    );
}

#[test]
fn should_install_a_version_once_when_threads_request_it_at_the_same_time() {
    let feed = FeedServer::start(&[FeedRelease::NEW]);
    let store = feed.create_store("concurrent");
    let installs: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| store.install("0.4.1")))
            .collect();

        threads
            .into_iter()
            .map(|thread| thread.join().expect("the thread ends"))
            .collect()
    });
    let downloads = std::fs::read_dir(store.folder().join(".downloads"))
        .map(Iterator::count)
        .unwrap_or_default();

    assert!(installs.iter().all(Result::is_ok), "{installs:?}");
    assert_eq!((store.list().len(), downloads), (1, 0));
}

#[test]
fn should_record_the_use_of_a_version_another_program_installed() {
    let feed = FeedServer::start(&[FeedRelease::OLD, FeedRelease::NEW]);
    let store = feed.create_store("adopted");
    let program = store
        .folder()
        .join("0.3.0")
        .join(greybel_toolchain::ReleaseArchive::PROGRAM);

    store.install("0.4.1").expect("installs the newest version");
    std::fs::create_dir_all(program.parent().expect("the version's folder"))
        .expect("creates the folder");

    for name in greybel_toolchain::ReleaseArchive::PROGRAMS {
        std::fs::write(
            greybel_toolchain::ReleaseArchive::resolve_program_path(
                program.parent().expect("the version's folder"),
                name,
            ),
            format!("{name} 0.3.0"),
        )
        .expect("writes the program");
    }

    // The folder date is old enough for pruning unless `record_use` updates the index.
    let folder_date = SystemTime::now() - Duration::from_hours(240);
    let folder_seconds = folder_date
        .duration_since(UNIX_EPOCH)
        .expect("after the epoch")
        .as_secs();

    VersionFolder::new(program.parent().expect("the version's folder")).set_date(folder_date);

    let read_last_use = || {
        store
            .list()
            .into_iter()
            .find(|toolchain| toolchain.version == "0.3.0")
            .map(|toolchain| toolchain.last_use)
    };
    let initial_last_use = read_last_use();

    store.record_use("0.3.0").expect("records the use");

    let removals = store.prune(Duration::from_hours(24), &[]);
    let last_use = read_last_use();

    assert_eq!(initial_last_use, Some(folder_seconds));
    assert!(removals.is_empty(), "{removals:?}");
    assert!(
        last_use.is_some_and(|last_use| last_use > folder_seconds),
        "{last_use:?}"
    );
}

#[cfg(unix)]
#[test]
fn should_copy_the_programs_of_its_version_without_downloading() {
    let feed = FeedServer::start(&[FeedRelease::NEW]);
    let store = feed.create_store("copy");
    let programs = ProgramFolder::create("copy", "0.4.1");
    let toolchain = store
        .find_or_install_from("0.4.1", Some(programs.path()))
        .expect("installs 0.4.1");
    let runtime = std::fs::read_to_string(store.folder().join("0.4.1/greybel-runtime"))
        .expect("reads the runtime");

    assert_eq!(
        toolchain.greybel_path(),
        store.folder().join("0.4.1/greybel")
    );
    assert_eq!(
        runtime,
        ProgramFolder::create_script("greybel-runtime", "0.4.1")
    );
    assert!(store.find_absent_programs("0.4.1").is_empty());
}

#[cfg(unix)]
#[test]
fn should_download_the_version_when_a_program_beside_it_is_another_version() {
    let feed = FeedServer::start(&[FeedRelease::NEW]);
    let store = feed.create_store("stale");
    let programs = ProgramFolder::create("stale", "0.4.1");

    programs.write("greybel-builder", "0.3.0");

    let installation = store.find_or_install_from("0.4.1", Some(programs.path()));
    let program = std::fs::read_to_string(FeedServer::resolve_program_path(&store, "0.4.1"))
        .expect("reads the downloaded program");

    assert!(installation.is_ok(), "{installation:?}");
    assert_eq!(program, "greybel 0.4.1");
}

#[cfg(unix)]
#[test]
fn should_replace_a_version_that_lacks_a_program() {
    let feed = FeedServer::start(&[FeedRelease::NEW]);
    let store = feed.create_store("incomplete");
    let programs = ProgramFolder::create("incomplete", "0.4.1");

    store
        .install_programs("0.4.1", programs.path())
        .expect("installs 0.4.1");
    std::fs::remove_file(store.folder().join("0.4.1/greybel-lsp")).expect("removes a program");

    store
        .find_or_install_from("0.4.1", Some(programs.path()))
        .expect("installs 0.4.1 again");

    assert!(store.find_absent_programs("0.4.1").is_empty());
}

#[cfg(unix)]
#[test]
fn should_keep_a_version_that_lacks_a_program_while_a_program_of_it_runs() {
    let feed = FeedServer::start(&[FeedRelease::NEW]);
    let store = feed.create_store("incomplete-lease");
    let programs = ProgramFolder::create("incomplete-lease", "0.4.1");

    store
        .install_programs("0.4.1", programs.path())
        .expect("installs 0.4.1");
    std::fs::remove_file(store.folder().join("0.4.1/greybel-lsp")).expect("removes a program");

    let lease = store.acquire_lease("0.4.1").expect("leases the version");
    let failure = store.find_or_install_from("0.4.1", Some(programs.path()));

    drop(lease);

    assert!(
        matches!(&failure, Err(ToolchainError::Incomplete { programs, .. }) if programs == "greybel-lsp"),
        "{failure:?}"
    );
}

#[cfg(unix)]
#[test]
fn should_copy_a_version_once_when_threads_request_it_at_the_same_time() {
    let feed = FeedServer::start(&[]);
    let store = feed.create_store("concurrent-copy");
    let programs = ProgramFolder::create("concurrent-copy", "0.4.1");
    let installs: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| store.find_or_install_from("0.4.1", Some(programs.path()))))
            .collect();

        threads
            .into_iter()
            .map(|thread| thread.join().expect("the thread ends"))
            .collect()
    });
    let downloads = std::fs::read_dir(store.folder().join(".downloads"))
        .map(Iterator::count)
        .unwrap_or_default();

    assert!(installs.iter().all(Result::is_ok), "{installs:?}");
    assert_eq!((store.list().len(), downloads), (1, 0));
    assert!(store.find_absent_programs("0.4.1").is_empty());
}

#[test]
fn should_not_count_a_folder_that_lacks_a_program_as_installed() {
    let feed = FeedServer::start(&[]);
    let store = feed.create_store("partial");
    let folder = store.folder().join("0.4.1");

    std::fs::create_dir_all(&folder).expect("creates the version's folder");
    std::fs::write(folder.join(ReleaseArchive::PROGRAM), "greybel 0.4.1").expect("writes greybel");

    assert_eq!(
        store.find("0.4.1", Some("^0.4")).expect("looks up 0.4.1"),
        None
    );
    assert!(store.list().is_empty());
}

#[test]
fn should_refuse_to_download_a_development_build() {
    let feed = FeedServer::start(&[FeedRelease::NEW]);
    let store = feed.create_store("development-download");
    let installation = store.install("dev/main");
    let client_installation = store.find_or_install_from("dev/main", None);

    assert!(
        matches!(&installation, Err(ToolchainError::Unbuilt { version, .. }) if version == "dev/main"),
        "{installation:?}"
    );
    assert!(
        installation
            .as_ref()
            .is_err_and(|error| error.to_string().contains("make install-toolchain")),
        "{installation:?}"
    );
    assert!(
        matches!(client_installation, Err(ToolchainError::Unbuilt { .. })),
        "{client_installation:?}"
    );
    assert!(!store.folder().join("dev").exists());
}

#[cfg(unix)]
#[test]
fn should_install_find_and_lease_a_development_build_in_its_branch_folder() {
    let feed = FeedServer::start(&[FeedRelease::NEW]);
    let store = feed.create_store("development");
    let programs = ProgramFolder::create("development", "dev/feature-x");

    store.install("0.4.1").expect("installs 0.4.1");

    let toolchain = store
        .replace_programs("dev/feature-x", programs.path())
        .expect("installs the build");
    let lease = store
        .acquire_lease("dev/feature-x")
        .expect("leases the build");
    let removal = store.remove("dev/feature-x");
    let versions: Vec<String> = store
        .list()
        .into_iter()
        .map(|toolchain| toolchain.version)
        .collect();

    drop(lease);

    assert_eq!(
        toolchain.greybel_path(),
        store
            .folder()
            .join("dev")
            .join("feature-x")
            .join(ReleaseArchive::PROGRAM)
    );
    assert_eq!(
        store
            .find("dev/feature-x", None)
            .expect("looks the build up"),
        store
            .list()
            .into_iter()
            .find(|toolchain| toolchain.version == "dev/feature-x")
    );
    assert_eq!(
        versions,
        vec!["0.4.1".to_owned(), "dev/feature-x".to_owned()]
    );
    assert!(
        matches!(removal, Err(ToolchainError::InUse { .. })),
        "{removal:?}"
    );
    assert!(
        store
            .folder()
            .join(".locks")
            .join("dev-feature-x.lock")
            .is_file()
    );
}

#[cfg(unix)]
#[test]
fn should_replace_a_development_build_with_a_new_one_unless_a_program_of_it_runs() {
    let feed = FeedServer::start(&[]);
    let store = feed.create_store("development-replacement");
    let programs = ProgramFolder::create("development-replacement", "dev/main");
    let runtime = store.folder().join("dev/main/greybel-runtime");

    store
        .replace_programs("dev/main", programs.path())
        .expect("installs the build");
    programs.write_script(
        "greybel-runtime",
        &format!(
            "{}# rebuilt\n",
            ProgramFolder::create_script("greybel-runtime", "dev/main")
        ),
    );
    store
        .replace_programs("dev/main", programs.path())
        .expect("replaces the build");

    let replacement_runtime = std::fs::read_to_string(&runtime).expect("reads the runtime");
    let lease = store.acquire_lease("dev/main").expect("leases the build");
    let replacement_with_lease = store.replace_programs("dev/main", programs.path());

    drop(lease);
    programs.write("greybel-builder", "dev/other");

    let mismatch = store.replace_programs("dev/main", programs.path());

    assert!(
        replacement_runtime.contains("rebuilt"),
        "{replacement_runtime}"
    );
    assert!(
        matches!(replacement_with_lease, Err(ToolchainError::InUse { .. })),
        "{replacement_with_lease:?}"
    );
    assert!(
        matches!(mismatch, Err(ToolchainError::Mismatch { .. })),
        "{mismatch:?}"
    );
    assert!(store.find_absent_programs("dev/main").is_empty());
    assert_eq!(
        std::fs::read_dir(store.folder().join(".downloads"))
            .map(Iterator::count)
            .unwrap_or_default(),
        0
    );
}

#[cfg(unix)]
#[test]
fn should_prune_an_idle_development_build_unless_a_program_of_it_runs() {
    let feed = FeedServer::start(&[FeedRelease::NEW]);
    let store = feed.create_store("development-prune");
    let programs = ProgramFolder::create("development-prune", "dev/main");

    store.install("0.4.1").expect("installs 0.4.1");
    store
        .replace_programs("dev/main", programs.path())
        .expect("installs the build");
    ToolchainIndexFile::from_store(&store).write_hour_old_index(&["0.4.1", "dev/main"]);

    let lease = store.acquire_lease("dev/main").expect("leases the build");
    let removals_with_lease = store.prune(Duration::from_secs(60), &[]);

    drop(lease);

    let removals = store.prune(Duration::from_secs(60), &[]);

    assert!(removals_with_lease.is_empty(), "{removals_with_lease:?}");
    assert_eq!(removals, vec!["dev/main".to_owned()]);
    assert!(!store.folder().join("dev/main").exists());
}

#[test]
fn should_refuse_a_development_name_outside_its_folder() {
    let feed = FeedServer::start(&[]);
    let store = feed.create_store("development-name");

    for version in ["dev/..", "dev/", "dev/a/b", "dev/a b"] {
        let failure = store.install(version);

        assert!(
            matches!(failure, Err(ToolchainError::InvalidVersion { .. })),
            "{version}: {failure:?}"
        );
    }
}
