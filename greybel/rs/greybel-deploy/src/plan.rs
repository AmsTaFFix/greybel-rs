use greybel_bundler::{AssetBundle, BuildOutput, OutputFile};
use greybel_documents::Uri;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployFile {
    pub path: String,
    pub content: String,
    pub is_temporary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeployCompilation {
    pub entries: Vec<String>,
    pub destination: String,
    pub allow_import: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct SizeViolation(pub String);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeployPlan {
    pub title: Option<String>,
    pub assets: Option<AssetBundle>,
    pub files: Vec<DeployFile>,
    pub compilation: Option<DeployCompilation>,
    pub temporary_folder: Option<String>,
}

impl DeployPlan {
    pub fn from_output(
        output: &BuildOutput,
        assets: Option<AssetBundle>,
    ) -> Result<Self, SizeViolation> {
        if let Some(message) = output.files.iter().find_map(OutputFile::size_violation) {
            return Err(SizeViolation(message));
        }

        let destination = &output.destination;
        let is_temporary = output.auto_compile.is_some();

        Ok(Self {
            title: None,
            assets: assets.filter(|assets| !assets.files.is_empty()),
            files: output
                .files
                .iter()
                .map(|file| DeployFile {
                    path: if is_temporary {
                        file.path.clone()
                    } else {
                        format!("{}/{}", output.upload_directory(), file.path)
                    },
                    content: file.code.clone(),
                    is_temporary,
                })
                .collect(),
            compilation: output.auto_compile.map(|auto_compile| DeployCompilation {
                entries: output
                    .entries
                    .iter()
                    .map(|entry| format!("{}/{entry}", destination.resources))
                    .collect(),
                destination: destination.directory.clone(),
                allow_import: auto_compile.allow_import,
            }),
            temporary_folder: is_temporary.then(|| destination.resources.clone()),
        })
    }

    /// Present only when the plan writes assets and no files or programs.
    #[must_use]
    pub fn asset_folder(&self) -> Option<&str> {
        match &self.assets {
            Some(assets) if self.files.is_empty() && self.compilation.is_none() => {
                Some(&assets.ingame_folder)
            }
            _ => None,
        }
    }

    #[must_use]
    pub fn with_title(self, root: Option<&Uri>, entry: Option<&Uri>) -> Self {
        Self {
            title: root
                .or(entry)
                .map(|uri| uri.basename().to_owned())
                .filter(|title| !title.is_empty()),
            ..self
        }
    }
}
