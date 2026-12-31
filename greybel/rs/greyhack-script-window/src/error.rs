use std::fmt;

/// An op the game's client would throw on (`KeyNotFoundException`, `ArgumentException`, `NullReferenceException`,
/// `FormatException`). The exception exits `Terminal.ApplyGuiOps`, which skips the remaining ops of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyError {
    UnknownWidget(String),
    /// `widgets.Add` of an id the window has; the new widget stays in the window, unnamed.
    DuplicateWidget(String),
    MissingId,
    Widget {
        id: String,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    NoWindow,
    WindowInvisible,
    UnknownWidget(String),
    Invisible(String),
    Inactive(String),
    WrongKind {
        id: String,
        kind: &'static str,
        action: &'static str,
    },
    InvalidValue {
        id: String,
        value: String,
    },
    SameValue(String),
}

impl fmt::Display for ApplyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownWidget(id) => write!(formatter, "the window has no widget {id}"),
            Self::DuplicateWidget(id) => write!(formatter, "the window already has a widget {id}"),
            Self::MissingId => write!(formatter, "the op has no widget id"),
            Self::Widget { id, reason } => write!(formatter, "widget {id} {reason}"),
        }
    }
}

impl std::error::Error for ApplyError {}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoWindow => write!(formatter, "no window is open"),
            Self::WindowInvisible => write!(formatter, "the window isn't shown"),
            Self::UnknownWidget(id) => write!(formatter, "the window has no widget {id}"),
            Self::Invisible(id) => write!(formatter, "widget {id} is hidden"),
            Self::Inactive(id) => write!(formatter, "widget {id} is disabled"),
            Self::WrongKind { id, kind, action } => {
                write!(formatter, "widget {id} ({kind}) can't {action}")
            }
            Self::InvalidValue { id, value } => {
                write!(formatter, "{value:?} isn't a value widget {id} can take")
            }
            Self::SameValue(id) => write!(formatter, "widget {id} already has that value"),
        }
    }
}

impl std::error::Error for Refusal {}
