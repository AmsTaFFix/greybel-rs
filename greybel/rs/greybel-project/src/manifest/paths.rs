use crate::manifest::{BuildSettings, Manifest, ProfileError, VariableSettings};

#[derive(Debug, thiserror::Error)]
pub enum ManifestPathError {
    #[error("{field} \"{path}\": greybel.json paths are separated by \"/\", also on Windows")]
    Backslash { field: String, path: String },
    #[error(
        "{field} \"{path}\": greybel.json paths are relative to the project folder, without a drive letter"
    )]
    Drive { field: String, path: String },
    #[error(transparent)]
    Profile(#[from] ProfileError),
}

impl Manifest {
    pub(crate) fn validate_paths(&self) -> Result<(), ManifestPathError> {
        self.validate_own_paths("")?;

        for name in self.profiles.keys() {
            self.with_profile(name)?
                .validate_own_paths(&format!("profiles.{name}."))?;
        }

        Ok(())
    }

    fn validate_own_paths(&self, prefix: &str) -> Result<(), ManifestPathError> {
        if prefix.is_empty() {
            Self::validate_path_entries("entries", &self.entries)?;
            Self::validate_path("exclude", &self.source.exclude)?;
        }

        self.build.validate_paths(prefix)?;

        self.run
            .variables
            .validate_paths(&format!("{prefix}run.variables"))
    }

    fn validate_path_entries(field: &str, paths: &[String]) -> Result<(), ManifestPathError> {
        paths
            .iter()
            .enumerate()
            .try_for_each(|(index, path)| Self::validate_path(&format!("{field}[{index}]"), path))
    }

    fn validate_path(field: &str, path: &str) -> Result<(), ManifestPathError> {
        if path.contains('\\') {
            return Err(ManifestPathError::Backslash {
                field: field.to_owned(),
                path: path.to_owned(),
            });
        }

        if let [letter, b':', ..] = path.as_bytes()
            && letter.is_ascii_alphabetic()
        {
            return Err(ManifestPathError::Drive {
                field: field.to_owned(),
                path: path.to_owned(),
            });
        }

        Ok(())
    }
}

impl BuildSettings {
    fn validate_paths(&self, prefix: &str) -> Result<(), ManifestPathError> {
        Manifest::validate_path(&format!("{prefix}build.output"), &self.output)?;

        if let Some(name) = &self.output_name {
            Manifest::validate_path(&format!("{prefix}build.outputName"), name)?;
        }

        Manifest::validate_path_entries(
            &format!("{prefix}build.assets.files"),
            &self.assets.files,
        )?;
        Manifest::validate_path_entries(
            &format!("{prefix}build.assets.exclude"),
            &self.assets.exclude,
        )?;

        if let Some(bundle) = &self.assets.bundle {
            Manifest::validate_path(
                &format!("{prefix}build.assets.bundle.module"),
                &bundle.module,
            )?;
        }

        for (index, pack) in self.pack.iter().enumerate() {
            let field = format!("{prefix}build.pack[{index}]");

            Manifest::validate_path_entries(&format!("{field}.files"), &pack.files)?;
            Manifest::validate_path(&format!("{field}.palette"), &pack.palette)?;
            Manifest::validate_path(&format!("{field}.output"), &pack.output)?;
            Manifest::validate_path(&format!("{field}.module"), &pack.module)?;
        }

        self.variables
            .validate_paths(&format!("{prefix}build.variables"))
    }
}

impl VariableSettings {
    fn validate_paths(&self, field: &str) -> Result<(), ManifestPathError> {
        Manifest::validate_path_entries(&format!("{field}.files"), &self.files)
    }
}
