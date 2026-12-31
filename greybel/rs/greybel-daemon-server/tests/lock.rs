use std::path::PathBuf;

use greybel_daemon_server::{DaemonRun, LockFile};
use greybel_test_support::TempFolder;

struct RunFixture;

impl RunFixture {
    fn create() -> DaemonRun {
        DaemonRun {
            pid: 4242,
            port: 41799,
            toolchain: "0.0.1".to_owned(),
            toolchain_folder: Some(PathBuf::from("/data/greybel/toolchains with space")),
            start_unix_millis: 1_765_465_200_000,
        }
    }
}

#[test]
fn should_refuse_a_lock_while_another_handle_has_it() {
    let folder = TempFolder::new("greybel-lock", std::iter::empty::<(&str, &str)>());
    let lock = LockFile::new(folder.path().join("daemon/41799.run.lock"));
    let guard = lock.try_acquire().expect("takes the lock");
    let is_free_while_locked = lock.try_acquire().expect("tries the lock").is_some();

    drop(guard);

    let is_free_after_release = lock.try_acquire().expect("tries the lock").is_some();

    assert_eq!((is_free_while_locked, is_free_after_release), (false, true));
}

#[test]
fn should_describe_the_owner_only_while_it_has_the_lock() {
    let folder = TempFolder::new("greybel-run-lock", std::iter::empty::<(&str, &str)>());
    let lock = LockFile::new(folder.path().join("41799.run.lock"));
    let mut guard = lock
        .try_acquire()
        .expect("takes the lock")
        .expect("the lock is free");

    guard
        .write(&RunFixture::create().to_text())
        .expect("writes the run");

    let run_with_lock = DaemonRun::find(&lock).expect("reads the run");

    drop(guard);

    let run_after_release = DaemonRun::find(&lock).expect("reads the run");

    assert_eq!(
        (run_with_lock, run_after_release),
        (Some(RunFixture::create()), None)
    );
}

#[test]
fn should_remove_a_lock_file_without_another_handle() {
    let folder = TempFolder::new("greybel-lock-removal", std::iter::empty::<(&str, &str)>());
    let lock = LockFile::new(folder.path().join("41799.start.lock"));

    lock.try_acquire()
        .expect("takes the lock")
        .expect("the lock is free")
        .remove()
        .expect("removes the lock");

    assert!(!lock.path().exists());
}

#[cfg(unix)]
#[test]
fn should_take_a_new_lock_when_the_owner_removed_the_file() {
    use std::time::Duration;

    let folder = TempFolder::new("greybel-lock-renewal", std::iter::empty::<(&str, &str)>());
    let lock = LockFile::new(folder.path().join("41799.start.lock"));
    let guard = lock
        .try_acquire()
        .expect("takes the lock")
        .expect("the lock is free");
    let waiter = {
        let lock = lock.clone();

        std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("Tokio's runtime builds")
                .block_on(lock.acquire(Duration::from_secs(10)))
                .expect("takes the next lock")
                .expect("the lock is free in time")
        })
    };

    std::thread::sleep(Duration::from_millis(200));
    guard.remove().expect("removes the lock");

    let next_guard = waiter.join().expect("the waiter ends");
    let is_free = lock.try_acquire().expect("tries the lock").is_some();

    drop(next_guard);

    assert_eq!((lock.path().exists(), is_free), (true, false));
}
