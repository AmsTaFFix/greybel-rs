use std::process::ExitCode;

/// The renderer's exit codes, which the bridge maps to start failures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RendererExit {
    Success = 0,
    Usage = 2,
    /// Ultralight's libraries are missing or incomplete.
    Library = 3,
    /// Ultralight created no renderer.
    Renderer = 4,
    /// The operating system refused the sandbox.
    Sandbox = 5,
}

impl RendererExit {
    pub fn from_code(code: i32) -> Option<Self> {
        [
            Self::Success,
            Self::Usage,
            Self::Library,
            Self::Renderer,
            Self::Sandbox,
        ]
        .into_iter()
        .find(|exit| *exit as i32 == code)
    }
}

impl From<RendererExit> for ExitCode {
    fn from(exit: RendererExit) -> Self {
        Self::from(exit as u8)
    }
}
