use crate::bridge::{Event, LoadStage, LogLevel, MessageLevel};

#[repr(C)]
pub struct BrowserText {
    pub data: *const u8,
    pub length: usize,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserStartStatus {
    Success = 0,
    AlreadyActive = 1,
    /// Ultralight's libraries are missing or incomplete.
    LibraryFailure = 2,
    RendererFailure = 3,
    InvalidFolder = 4,
    /// The operating system refused the renderer's sandbox.
    SandboxFailure = 5,
    /// The renderer process failed to start; a log event has the reason.
    ProcessFailure = 6,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserEventKind {
    /// `view`, `name`, `argument`, `is_trusted`.
    Command = 0,
    /// `view`, `level` ([`BrowserMessageLevel`]), `message`, `source`, `line`, `column`.
    Console = 1,
    /// `view`, `cursor` (Ultralight's `ULCursor`).
    Cursor = 2,
    /// `view`, `stage`, `url`, and for [`BrowserLoadStage::Failure`] `error_code`, `description`, `domain`.
    Load = 3,
    /// `level` ([`BrowserLogLevel`]), `message`.
    Log = 4,
    /// `view`, `operation`, `text`: a page wrote `text` during a Copy or Cut operation.
    Clipboard = 5,
    /// `exit_code`, -1 without one: the renderer exited while active, with its views.
    Exit = 6,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserLoadStage {
    Begin = 0,
    Finish = 1,
    Failure = 2,
    DomReady = 3,
    WindowObjectReady = 4,
}

/// Ultralight's `ULMessageLevel`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserMessageLevel {
    Log = 0,
    Warning = 1,
    Error = 2,
    Debug = 3,
    Information = 4,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserLogLevel {
    Fatal = 0,
    Error = 1,
    Warning = 2,
    Information = 3,
    Debug = 4,
}

/// The fields of an event; those its kind does not use are zero or empty.
#[repr(C)]
pub struct BrowserEvent {
    pub kind: BrowserEventKind,
    pub view: u32,
    pub level: u32,
    pub cursor: i32,
    pub stage: BrowserLoadStage,
    pub error_code: i32,
    pub line: u32,
    pub column: u32,
    pub exit_code: i32,
    /// The renderer dispatched the bridge's mouse or keyboard input when the page sent the command.
    pub is_trusted: bool,
    /// The Copy or Cut operation that authorized a clipboard write.
    pub operation: u64,
    pub name: BrowserText,
    pub argument: BrowserText,
    pub message: BrowserText,
    pub source: BrowserText,
    pub url: BrowserText,
    pub description: BrowserText,
    pub domain: BrowserText,
    pub text: BrowserText,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserFrameStatus {
    NoNewFrame = 0,
    NewFrame = 1,
    /// `frame` has the frame's size.
    SizeMismatch = 2,
    UnknownView = 3,
}

/// Size of a view's frame: BGRA rows from the bottom up, `width * 4` bytes each, as Unity's textures store them.
#[repr(C)]
pub struct BrowserFrame {
    pub width: u32,
    pub height: u32,
}

#[repr(u32)]
pub enum BrowserMouseAction {
    Move = 0,
    Press = 1,
    Release = 2,
}

#[repr(u32)]
pub enum BrowserMouseButton {
    None = 0,
    Left = 1,
    Middle = 2,
    Right = 3,
}

#[repr(u32)]
pub enum BrowserScrollUnit {
    Pixel = 0,
    Page = 1,
}

#[repr(u32)]
pub enum BrowserKeyAction {
    Down = 0,
    Up = 1,
    RawDown = 2,
    Character = 3,
}

#[repr(u32)]
pub enum BrowserKeyModifier {
    Alt = 1,
    Control = 2,
    /// Command on macOS.
    Meta = 4,
    Shift = 8,
}

impl BrowserText {
    pub(super) const EMPTY: Self = Self {
        data: std::ptr::null(),
        length: 0,
    };

    pub(super) fn from_text(text: &str) -> Self {
        Self {
            data: text.as_ptr(),
            length: text.len(),
        }
    }
}

impl BrowserEvent {
    fn with_kind(kind: BrowserEventKind) -> Self {
        Self {
            kind,
            view: 0,
            level: 0,
            cursor: 0,
            stage: BrowserLoadStage::Begin,
            error_code: 0,
            line: 0,
            column: 0,
            exit_code: 0,
            is_trusted: false,
            operation: 0,
            name: BrowserText::EMPTY,
            argument: BrowserText::EMPTY,
            message: BrowserText::EMPTY,
            source: BrowserText::EMPTY,
            url: BrowserText::EMPTY,
            description: BrowserText::EMPTY,
            domain: BrowserText::EMPTY,
            text: BrowserText::EMPTY,
        }
    }

    pub(super) fn from_event(event: &Event) -> Self {
        match event {
            Event::Command {
                view,
                name,
                argument,
                is_trusted,
            } => Self {
                view: *view,
                name: BrowserText::from_text(name),
                argument: BrowserText::from_text(argument),
                is_trusted: *is_trusted,
                ..Self::with_kind(BrowserEventKind::Command)
            },
            Event::Console {
                view,
                level,
                message,
                source,
                line,
                column,
            } => Self {
                view: *view,
                level: match level {
                    MessageLevel::Log => BrowserMessageLevel::Log,
                    MessageLevel::Warning => BrowserMessageLevel::Warning,
                    MessageLevel::Error => BrowserMessageLevel::Error,
                    MessageLevel::Debug => BrowserMessageLevel::Debug,
                    MessageLevel::Information => BrowserMessageLevel::Information,
                } as u32,
                message: BrowserText::from_text(message),
                source: BrowserText::from_text(source),
                line: *line,
                column: *column,
                ..Self::with_kind(BrowserEventKind::Console)
            },
            Event::Cursor { view, cursor } => Self {
                view: *view,
                cursor: *cursor,
                ..Self::with_kind(BrowserEventKind::Cursor)
            },
            Event::Load {
                view,
                stage,
                url,
                failure,
            } => {
                let mut load = Self {
                    view: *view,
                    stage: match stage {
                        LoadStage::Begin => BrowserLoadStage::Begin,
                        LoadStage::Finish => BrowserLoadStage::Finish,
                        LoadStage::Failure => BrowserLoadStage::Failure,
                        LoadStage::DomReady => BrowserLoadStage::DomReady,
                        LoadStage::WindowObjectReady => BrowserLoadStage::WindowObjectReady,
                    },
                    url: BrowserText::from_text(url),
                    ..Self::with_kind(BrowserEventKind::Load)
                };

                if let Some(failure) = failure {
                    load.error_code = failure.code;
                    load.description = BrowserText::from_text(&failure.description);
                    load.domain = BrowserText::from_text(&failure.domain);
                }

                load
            }
            Event::Log { level, message } => Self {
                level: match level {
                    LogLevel::Fatal => BrowserLogLevel::Fatal,
                    LogLevel::Error => BrowserLogLevel::Error,
                    LogLevel::Warning => BrowserLogLevel::Warning,
                    LogLevel::Information => BrowserLogLevel::Information,
                    LogLevel::Debug => BrowserLogLevel::Debug,
                } as u32,
                message: BrowserText::from_text(message),
                ..Self::with_kind(BrowserEventKind::Log)
            },
            Event::Clipboard {
                view,
                operation,
                text,
            } => Self {
                view: *view,
                operation: *operation,
                text: BrowserText::from_text(text),
                ..Self::with_kind(BrowserEventKind::Clipboard)
            },
            Event::Exit { code } => Self {
                exit_code: code.unwrap_or(-1),
                ..Self::with_kind(BrowserEventKind::Exit)
            },
        }
    }
}
