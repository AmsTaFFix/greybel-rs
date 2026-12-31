use greybel_documents::{DocumentError, Uri};
use greybel_transpiler::TranspileError;

#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error("No entry files to build.")]
    NoEntries,
    #[error("An output name needs exactly one entry file, not {0}.")]
    OutputNameWithEntries(usize),
    #[error("{} and {} share no folder.", .0.label(), .1.label())]
    NoCommonFolder(Uri, Uri),
    #[error(
        "Installer scripts of at most {max_chars} characters cannot fit a file's installer code ({required_chars} characters)."
    )]
    MaxCharsTooSmall {
        max_chars: usize,
        required_chars: usize,
    },
    #[error(
        "Splitting {path}: expanded source has {chars} characters; Grey Hack compiles at most 4,000,000."
    )]
    SplitProgramLengthLimit { path: String, chars: usize },
    #[error(
        "Splitting {path}: line {line} has {chars} characters, over the configured maximum of {max_chars}; move a line break into it."
    )]
    SplitLineLengthLimit {
        path: String,
        line: usize,
        chars: usize,
        max_chars: usize,
    },
    #[error(
        "Splitting {path}: it imports oversized {dependency}; only entry files can import split output because Grey Hack expands imports once."
    )]
    SplitImportDepth { path: String, dependency: String },
    #[error("Splitting {file}: part {path} already exists in the build output.")]
    SplitPartCollision { file: String, path: String },
    #[error(transparent)]
    Transpile(#[from] TranspileError),
}

impl From<DocumentError> for BuildError {
    fn from(error: DocumentError) -> Self {
        Self::Transpile(TranspileError::Load(error))
    }
}

pub type Result<T, E = BuildError> = std::result::Result<T, E>;
