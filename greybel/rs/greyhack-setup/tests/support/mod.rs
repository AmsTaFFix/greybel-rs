pub mod download;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use greyhack_setup::game::{GameLayout, GameProcess};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

pub struct TestGameProcess(pub bool);

impl GameProcess for TestGameProcess {
    fn is_active(&self, _game: &GameLayout) -> bool {
        self.0
    }
}

pub struct TemporaryFolder {
    path: PathBuf,
}

impl TemporaryFolder {
    pub fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);

        let path = std::env::temp_dir().join(format!(
            "greyhack-setup-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));

        std::fs::create_dir_all(&path).expect("a temporary folder");

        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    pub fn create_game(&self) -> GameLayout {
        std::fs::create_dir_all(self.join("Grey Hack.app/Contents/Resources/Data/Managed"))
            .expect("the game's folders");

        GameLayout::from_folder(&self.path).expect("the game")
    }

    pub fn write(&self, path: &str, text: &str) -> PathBuf {
        let full = self.join(path);

        std::fs::create_dir_all(full.parent().expect("a folder")).expect("the folder");
        std::fs::write(&full, text).expect("the file");

        full
    }

    pub fn copy_fixture(&self, fixture: &str, path: &str) -> PathBuf {
        let full = self.join(path);

        std::fs::create_dir_all(full.parent().expect("a folder")).expect("the folder");
        std::fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures")
                .join(fixture),
            &full,
        )
        .expect("the fixture");

        full
    }

    pub fn create_archive(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let path = self.join(name);
        let mut zip = ZipWriter::new(std::fs::File::create(&path).expect("the archive"));

        for (file, text) in files {
            zip.start_file(*file, SimpleFileOptions::default())
                .expect("an entry");
            zip.write_all(text.as_bytes()).expect("its content");
        }

        zip.finish().expect("the archive");

        path
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
