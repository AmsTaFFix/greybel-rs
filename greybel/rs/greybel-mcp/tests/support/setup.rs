use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct FakeGame {
    folder: PathBuf,
}

impl FakeGame {
    pub fn new(files: &[&str]) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);

        let folder = std::env::temp_dir().join(format!(
            "greybel-mcp-game-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));

        for file in ["Grey Hack.app/Contents/Resources/Data/Managed/.keep"]
            .iter()
            .chain(files)
        {
            let path = folder.join(file);

            std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
            std::fs::write(path, "").expect("the file");
        }

        Self { folder }
    }

    pub fn path(&self) -> &Path {
        &self.folder
    }
}

impl Drop for FakeGame {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
