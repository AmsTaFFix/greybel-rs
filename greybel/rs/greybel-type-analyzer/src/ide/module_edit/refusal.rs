use std::fmt;

use greybel_core::{Ast, Span};
use greybel_documents::Uri;

use crate::ide::Location;

/// Why an edit isn't possible, with the place that stands in the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditRefusal {
    pub reason: String,
    pub location: Option<Location>,
}

impl EditRefusal {
    pub(in crate::ide) fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            location: None,
        }
    }

    pub(in crate::ide) fn at(location: Location, reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            location: Some(location),
        }
    }

    pub(in crate::ide) fn in_file(
        uri: &Uri,
        ast: &Ast,
        span: Span,
        reason: impl Into<String>,
    ) -> Self {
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

impl fmt::Display for EditRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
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
