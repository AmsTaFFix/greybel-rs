use std::fmt::Display;
use std::path::{Path, PathBuf};

pub struct OutputFolder {
    update_variable: &'static str,
    folder: PathBuf,
    package: &'static str,
}

impl OutputFolder {
    #[must_use]
    pub fn create_typescript(folder: impl Into<PathBuf>, package: &'static str) -> Self {
        Self::new("UPDATE_TS", folder, package)
    }

    #[must_use]
    pub fn create_csharp(folder: impl Into<PathBuf>, package: &'static str) -> Self {
        Self::new("UPDATE_CS", folder, package)
    }

    #[must_use]
    pub fn create_greyscript(folder: impl Into<PathBuf>, package: &'static str) -> Self {
        Self::new("UPDATE_GREYSCRIPT", folder, package)
    }

    fn new(
        update_variable: &'static str,
        folder: impl Into<PathBuf>,
        package: &'static str,
    ) -> Self {
        Self {
            update_variable,
            folder: folder.into(),
            package,
        }
    }

    pub fn assert_up_to_date(&self, file: impl AsRef<Path>, text: impl Display) {
        let path = self.folder.join(file);
        let text = text.to_string();
        let variable = self.update_variable;

        if std::env::var_os(variable).is_some() {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder).expect("the generated file's folder is created");
            }

            std::fs::write(&path, &text).expect("the generated file is written");
        }

        let on_disk_text = std::fs::read_to_string(&path).unwrap_or_default();

        assert!(
            on_disk_text == text,
            "{} is out of date; run `{variable}=1 cargo test -p {}`",
            path.display(),
            self.package
        );
    }
}
