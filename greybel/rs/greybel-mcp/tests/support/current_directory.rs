use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

/// A test that changes the process's current directory excludes all other tests.
static LOCK: RwLock<()> = RwLock::new(());

pub struct CurrentDirectory {
    initial: PathBuf,
    _lock: RwLockWriteGuard<'static, ()>,
}

impl CurrentDirectory {
    pub fn share() -> RwLockReadGuard<'static, ()> {
        LOCK.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn enter(folder: &Path) -> Self {
        let lock = LOCK.write().unwrap_or_else(PoisonError::into_inner);
        let initial = std::env::current_dir().expect("a current directory");

        std::env::set_current_dir(folder).expect("enters the folder");

        Self {
            initial,
            _lock: lock,
        }
    }
}

impl Drop for CurrentDirectory {
    fn drop(&mut self) {
        if let Err(error) = std::env::set_current_dir(&self.initial) {
            eprintln!(
                "the current directory {} can't be restored: {error}",
                self.initial.display()
            );
        }
    }
}
