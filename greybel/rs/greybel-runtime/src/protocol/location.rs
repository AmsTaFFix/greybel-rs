use greybel_core::{ColumnSettings, LineIndex};
use greybel_documents::{AsyncResourceProvider, DocumentError};
use greybel_interpreter::Location;

use super::SourceLocation;

impl SourceLocation {
    pub(crate) async fn from_syntax_error(
        error: &DocumentError,
        provider: &impl AsyncResourceProvider,
    ) -> Option<Self> {
        let DocumentError::Parse { target, error } = error else {
            return None;
        };
        let source = provider.read(target).await.ok().flatten()?;
        let position =
            LineIndex::new(&source).position(error.span.start, ColumnSettings::default());

        Some(Self {
            uri: target.to_string(),
            line: position.line,
            character: position.character,
        })
    }
}

impl From<&Location> for SourceLocation {
    fn from(location: &Location) -> Self {
        Self {
            uri: location.uri.to_string(),
            line: location.line,
            character: location.character,
        }
    }
}
