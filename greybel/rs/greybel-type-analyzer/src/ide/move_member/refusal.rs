use std::fmt;

use greybel_core::{Ast, Span};
use greybel_documents::Uri;

use crate::ide::Location;

/// Why a member can't be moved, with the place that stands in the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveRefusal {
    pub reason: String,
    pub location: Option<Location>,
}

impl MoveRefusal {
    pub(super) fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            location: None,
        }
    }

    pub(super) fn at(location: Location, reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            location: Some(location),
        }
    }

    pub(super) fn in_file(uri: &Uri, ast: &Ast, span: Span, reason: impl Into<String>) -> Self {
        Self::at(
            Location {
                uri: uri.clone(),
                range: ast
                    .lines()
                    .range(span, greybel_core::ColumnSettings::default()),
            },
            reason,
        )
    }
}

impl fmt::Display for MoveRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Can't move: ")?;

        if let Some(location) = &self.location {
            write!(
                f,
                "{}:{}: ",
                location.uri.label(),
                location.range.start.line
            )?;
        }

        write!(f, "{}.", self.reason)
    }
}
