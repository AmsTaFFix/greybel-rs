use crate::style::Rgba;

#[derive(Debug, Clone, PartialEq)]
pub struct InputFieldSetup {
    pub line_type: LineType,
    /// 0 is none.
    pub character_limit: usize,
    /// `characterValidation` `Regex` with its `regexValue`.
    pub regex: Option<String>,
    /// The password content type's `asteriskChar`.
    pub mask: Option<char>,
    pub restores_on_escape: bool,
    pub selects_all_on_focus: bool,
    pub caret: Rgba,
    pub caret_width: f32,
    pub caret_blink_rate: f32,
    pub selection: Rgba,
    pub has_submit: bool,
}

/// `TMP_InputField.LineType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineType {
    SingleLine,
    MultiLineSubmit,
    MultiLineNewline,
}
