use std::fmt::Write as _;

use crate::error::ErrorCode;
use crate::lexer::Keyword;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BlockDiagnostic {
    #[error("'{end}' without matching '{block}'")]
    UnmatchedEnd { end: String, block: &'static str },
    #[error("'{0}' without matching block starter")]
    MissingStarter(&'static str),
    #[error("{}", Self::format_missing_end(.block, *.requires_end_keyword))]
    MissingEnd {
        block: &'static str,
        requires_end_keyword: bool,
        outer_block: Option<(&'static str, u32)>,
    },
}

impl BlockDiagnostic {
    fn format_missing_end(block: &str, requires_end_keyword: bool) -> String {
        if requires_end_keyword {
            format!(
                "'{block}' without matching '{} {block}'",
                Keyword::End.as_str()
            )
        } else {
            "unmatched block opener".to_owned()
        }
    }

    #[must_use]
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::UnmatchedEnd { .. } | Self::MissingStarter(_) => ErrorCode::UnmatchedEnd,
            Self::MissingEnd { .. } => ErrorCode::UnclosedBlock,
        }
    }

    #[must_use]
    pub fn hint(&self) -> Option<String> {
        match self {
            Self::UnmatchedEnd { .. } | Self::MissingStarter(_) => None,
            Self::MissingEnd {
                block, outer_block, ..
            } => {
                let mut hint = format!("Add 'end {block}' to close this block");

                if let Some((parent, line)) = outer_block {
                    let _ = write!(hint, " (inside '{parent}' at line {line})");
                }

                Some(hint)
            }
        }
    }
}
