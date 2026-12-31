use std::collections::BTreeMap;
use std::path::PathBuf;

use clap::Args;
use greybel_project::VariableFile;

use crate::report::Failure;

#[derive(Debug, Clone, Default, Args)]
pub struct VariableOptions {
    /// Read files with one `NAME=value` assignment per line; lines starting with `#` are comments.
    #[arg(long = "env-files", value_name = "FILE", num_args = 1..)]
    pub files: Vec<PathBuf>,
    /// Apply these `NAME=value` assignments after all environment files.
    #[arg(long = "env-vars", value_name = "VAR", num_args = 1..)]
    pub assignments: Vec<String>,
}

impl VariableOptions {
    pub fn apply(&self, values: &mut BTreeMap<String, String>) -> Result<(), Failure> {
        for file in &self.files {
            let content = std::fs::read_to_string(file).map_err(|error| {
                Failure::from_input(format!(
                    "Can't read the environment variables in {}: {error}",
                    file.display()
                ))
            })?;

            VariableFile::new(&content).insert_into(values);
        }

        for assignment in &self.assignments {
            VariableFile::new(assignment).insert_into(values);
        }

        Ok(())
    }
}
