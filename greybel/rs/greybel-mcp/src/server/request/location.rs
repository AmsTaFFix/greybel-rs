use std::fmt;

use greybel_builder::protocol::BuildFailure;
use greybel_documents::Uri;
use greybel_documents_fs_provider::FsProvider;
use greybel_runtime::protocol::LaunchFailure;

pub(crate) struct Location<'a> {
    pub uri: &'a str,
    pub line: u32,
    pub character: u32,
}

impl fmt::Display for Location<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = Uri::parse(self.uri).map_or_else(
            |_| self.uri.to_owned(),
            |uri| FsProvider::display_path(&uri),
        );

        write!(f, "{path}:{}:{}", self.line, self.character)
    }
}

pub(crate) struct BuildFailureText<'a>(pub &'a BuildFailure);

impl fmt::Display for BuildFailureText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            BuildFailure::Invalid {
                location: Some(location),
                ..
            } => write!(
                f,
                "{} at {}",
                self.0,
                Location {
                    uri: &location.uri,
                    line: location.line,
                    character: location.character,
                }
            ),
            failure => write!(f, "{failure}"),
        }
    }
}

pub(crate) struct LaunchFailureText<'a>(pub &'a LaunchFailure);

impl fmt::Display for LaunchFailureText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            LaunchFailure::Invalid {
                location: Some(location),
                ..
            } => write!(
                f,
                "The program has an error: {} at {}",
                self.0,
                Location {
                    uri: &location.uri,
                    line: location.line,
                    character: location.character,
                }
            ),
            LaunchFailure::Invalid { location: None, .. } => {
                write!(f, "The program has an error: {}", self.0)
            }
            failure => write!(f, "{failure}"),
        }
    }
}
