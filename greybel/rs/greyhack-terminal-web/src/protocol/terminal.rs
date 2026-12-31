pub use crate::bindings::terminal_provider::*;

impl LineLimits {
    #[must_use]
    pub fn split_rule(&self) -> text_mesh_core::LineSplitRule {
        text_mesh_core::LineSplitRule::Limits(text_mesh_core::LineLimits::new(
            self.text_per_line as usize,
            self.tags_per_line.map(|limit| limit as usize),
        ))
    }
}
