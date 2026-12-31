#[cfg(feature = "dotnet")]
mod dotnet;
mod native;

#[cfg(feature = "dotnet")]
pub use dotnet::DotnetRegexEngine;
pub use native::{NativeRegexEngine, PatternError};

#[cfg(feature = "dotnet")]
pub type DefaultRegexEngine = DotnetRegexEngine;
#[cfg(not(feature = "dotnet"))]
pub type DefaultRegexEngine = NativeRegexEngine;

bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct RegexOptions: i32 {
        const IGNORE_CASE = 1;
        const MULTILINE = 2;
        const EXPLICIT_CAPTURE = 4;
        const SINGLELINE = 16;
        const IGNORE_PATTERN_WHITESPACE = 32;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    /// Offset in UTF-16 code units.
    pub index: usize,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RegexError {
    #[error("the match timed out")]
    Timeout,
    #[error("{0}")]
    Failure(String),
    #[error("{0}")]
    NativeLimit(String),
}

pub trait RegexEngine {
    fn is_match(
        &self,
        input: &str,
        pattern: &str,
        options: RegexOptions,
    ) -> Result<bool, RegexError>;

    fn matches(
        &self,
        input: &str,
        pattern: &str,
        options: RegexOptions,
    ) -> Result<Vec<Match>, RegexError>;

    /// Text between matches, interleaved with each match's captured groups.
    fn split(
        &self,
        input: &str,
        pattern: &str,
        options: RegexOptions,
    ) -> Result<Vec<String>, RegexError>;

    /// The replacement string uses .NET `$` substitutions.
    fn replace(
        &self,
        input: &str,
        pattern: &str,
        replacement: &str,
        options: RegexOptions,
    ) -> Result<String, RegexError>;
}
