use std::path::Path;

use pelite::PeFile;

pub(crate) struct Assembly<'a> {
    path: &'a Path,
}

impl<'a> Assembly<'a> {
    pub(crate) fn new(path: &'a Path) -> Self {
        Self { path }
    }

    pub(crate) fn product_version(&self) -> String {
        let Ok(bytes) = std::fs::read(self.path) else {
            return String::new();
        };
        let version = PeFile::from_bytes(&bytes)
            .ok()
            .and_then(|file| file.resources().ok())
            .and_then(|resources| resources.version_info().ok())
            .and_then(|version_info| {
                version_info
                    .translation()
                    .iter()
                    .find_map(|&language| version_info.value(language, "ProductVersion"))
            })
            .unwrap_or_default();

        version.split('+').next().unwrap_or_default().to_owned()
    }
}
