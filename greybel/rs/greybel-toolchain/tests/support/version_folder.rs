use std::path::Path;
use std::time::SystemTime;

pub struct VersionFolder<'a> {
    path: &'a Path,
}

impl<'a> VersionFolder<'a> {
    pub const fn new(path: &'a Path) -> Self {
        Self { path }
    }

    /// Opens the folder as a file, which Windows allows with `FILE_FLAG_BACKUP_SEMANTICS`.
    pub fn set_date(&self, date: SystemTime) {
        let mut options = std::fs::OpenOptions::new();

        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt as _;

            options.write(true).custom_flags(0x0200_0000);
        }

        options
            .open(self.path)
            .and_then(|file| file.set_modified(date))
            .expect("sets the folder's date");
    }
}
