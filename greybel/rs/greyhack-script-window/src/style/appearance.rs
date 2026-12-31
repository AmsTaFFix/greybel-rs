use std::sync::Arc;

use crate::style::WindowSetup;
use crate::text::TextEngine;

#[derive(Debug, Clone)]
pub struct Appearance {
    setup: WindowSetup,
    text: TextEngine,
}

impl Appearance {
    #[must_use]
    pub fn new(setup: WindowSetup) -> Arc<Self> {
        Arc::new(Self {
            setup,
            text: TextEngine::new(),
        })
    }

    /// The game's measured prefabs and default theme from the text-mesh bundle.
    #[must_use]
    pub fn game() -> Arc<Self> {
        Self::new(WindowSetup::game().clone())
    }

    #[must_use]
    pub const fn setup(&self) -> &WindowSetup {
        &self.setup
    }

    #[must_use]
    pub const fn text(&self) -> &TextEngine {
        &self.text
    }
}
