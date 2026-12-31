use std::fs::File;
use std::io::{self, Write as _};
use std::path::PathBuf;

pub struct PngFile {
    path: PathBuf,
}

impl PngFile {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn write(&self, png: &[u8]) -> io::Result<()> {
        let mut file = File::create(&self.path)?;

        file.write_all(png)?;

        file.flush()
    }
}
