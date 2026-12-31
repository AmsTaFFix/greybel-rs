/// Grey Hack script GUI errors; string payloads `.0` are intrinsic names.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GuiError {
    #[error("create_window: a window is already open")]
    WindowOpen,
    #[error("create_window: title too large")]
    TitleLength,
    #[error("{0}: id too large")]
    IdLength(&'static str),
    #[error("{0}: text too large")]
    TextLength(&'static str),
    #[error("{0}: too many items")]
    ItemCount(&'static str),
    #[error("{0}: item too large")]
    ItemLength(&'static str),
    #[error("{0}: id already in use: {1}")]
    IdInUse(&'static str, String),
    #[error("{0}: too many widgets in the window")]
    WidgetCount(&'static str),
    #[error("{0}: too many inputs in the window")]
    InputCount(&'static str),
    #[error("{0}: too much input text in the window")]
    InputText(&'static str),
    #[error("{0}: invalid value")]
    InvalidValue(&'static str),
    #[error("{0}: too much text in the window")]
    WindowText(&'static str),
    #[error("{0}: too many rows in the window")]
    ListRows(&'static str),
    #[error("set_text: widget has no text")]
    NoText,
    #[error("set_value: widget has no value")]
    NoValue,
    #[error("set_items: widget has no items")]
    NoItems,
    #[error("set_enabled: widget cannot be disabled")]
    NotInteractive,
    #[error("set_color: widget has no color")]
    NoColor,
    #[error("set_color: invalid color")]
    InvalidColor,
}
