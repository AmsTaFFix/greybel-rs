use std::process::Command;

use vm::snapshot::SnapshotRepository;

use crate::support::TestRepository;

#[test]
fn should_snapshot_uncommitted_changes_without_staging_them() {
    let repository = TestRepository::new();

    repository.write("tracked.txt", "changed");
    repository.write("new.txt", "new");

    let snapshots = SnapshotRepository::new(repository.path(), "windows");
    let snapshot = snapshots
        .create_snapshot(&repository.path().join(".git/vm-index"))
        .expect("a snapshot");

    assert_eq!(
        repository.run_git(&["show", &format!("{}:new.txt", snapshot.commit)]),
        "new"
    );
    assert_eq!(
        repository.run_git(&["show", &format!("{}:tracked.txt", snapshot.commit)]),
        "changed"
    );
    assert_eq!(repository.run_git(&["diff", "--cached", "--name-only"]), "");
    assert_eq!(
        repository.run_git(&["status", "--porcelain"]),
        "M tracked.txt\n?? new.txt"
    );
}

#[test]
fn should_reuse_the_snapshot_of_an_unchanged_working_tree() {
    let repository = TestRepository::new();
    let snapshots = SnapshotRepository::new(repository.path(), "windows");
    let index = repository.path().join(".git/vm-index");

    repository.write("tracked.txt", "changed");

    let first = snapshots.create_snapshot(&index).expect("a snapshot");
    let second = snapshots.create_snapshot(&index).expect("a snapshot");

    repository.write("tracked.txt", "changed again");

    let third = snapshots.create_snapshot(&index).expect("a snapshot");

    assert_eq!(first, second);
    assert_ne!(first.commit, third.commit);
}

#[test]
fn should_bundle_only_what_the_guest_snapshot_lacks() {
    let repository = TestRepository::new();
    let snapshots = SnapshotRepository::new(repository.path(), "windows");
    let index = repository.path().join(".git/vm-index");
    let bundle = repository.path().join("snapshot.bundle");
    let first = snapshots.create_snapshot(&index).expect("a snapshot");

    assert!(
        !snapshots
            .write_bundle(&first, Some(&first.commit), &bundle)
            .expect("a bundle")
    );

    snapshots
        .record_guest_snapshot(&first)
        .expect("a recorded guest snapshot");
    repository.write("tracked.txt", "changed");

    let second = snapshots.create_snapshot(&index).expect("a snapshot");

    assert!(
        snapshots
            .write_bundle(
                &second,
                snapshots.find_guest_snapshot().expect("a ref").as_deref(),
                &bundle
            )
            .expect("a bundle")
    );

    let heads = repository.run_git(&["bundle", "list-heads", &bundle.to_string_lossy()]);
    let verification = Command::new("git")
        .current_dir(repository.path())
        .args(["bundle", "verify", &bundle.to_string_lossy()])
        .output()
        .expect("git runs");

    assert_eq!(heads, format!("{} refs/vm/windows/snapshot", second.commit));

    let report = format!(
        "{}{}",
        String::from_utf8_lossy(&verification.stdout),
        String::from_utf8_lossy(&verification.stderr)
    );

    assert!(
        report.contains(&repository.run_git(&["rev-parse", "HEAD"])),
        "{report}"
    );
}
