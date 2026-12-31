use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Folders named after a hash of their content, created once and never rewritten, so every test process of one build
/// shares a folder and a program started from it outlives the process that started it: Windows refuses to replace a
/// file a running program uses.
pub struct SnapshotFolder {
    parent: PathBuf,
    prefix: String,
}

impl SnapshotFolder {
    /// Folders of older builds and ended processes a running test may still use; older ones are removed.
    const STALE_AGE: Duration = Duration::from_hours(24);

    #[must_use]
    pub fn new(parent: &Path, name: &str) -> Self {
        Self {
            parent: parent.to_owned(),
            prefix: format!("{name}-"),
        }
    }

    /// The folder of `hash`; unless it exists, `fill` writes it in a folder of this process, which is then renamed:
    /// processes starting at once each create one, and the first rename wins.
    pub fn resolve(&self, hash: u64, fill: impl FnOnce(&Path)) -> PathBuf {
        let folder = self.parent.join(format!("{}{hash:016x}", self.prefix));

        if !folder.is_dir() {
            let partial = folder.with_extension(std::process::id().to_string());

            std::fs::create_dir_all(&partial)
                .unwrap_or_else(|error| panic!("{} can't be created: {error}", partial.display()));
            fill(&partial);

            if std::fs::rename(&partial, &folder).is_err() {
                let _ = std::fs::remove_dir_all(&partial);

                assert!(folder.is_dir(), "{} can't be created", folder.display());
            }
        }

        Self::remove_stale(&self.parent, &self.prefix, &folder);

        folder
    }

    /// Removes the folders in `parent` whose names start with `prefix` and that weren't modified for a day.
    pub fn remove_stale(parent: &Path, prefix: &str, current: &Path) {
        let Ok(entries) = std::fs::read_dir(parent) else {
            return;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            let is_old = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|modification| SystemTime::now().duration_since(modification).ok())
                .is_some_and(|age| age > Self::STALE_AGE);

            if path != current && is_old && entry.file_name().to_string_lossy().starts_with(prefix)
            {
                let _ = std::fs::remove_dir_all(&path);
            }
        }
    }
}
