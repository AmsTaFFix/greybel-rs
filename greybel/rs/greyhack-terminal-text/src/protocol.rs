use text_mesh_core::LineSplitRule;

pub use crate::bindings::terminal_text_provider::*;

impl LineLimits {
    #[must_use]
    pub fn split_rule(&self) -> LineSplitRule {
        LineSplitRule::Limits(text_mesh_core::LineLimits::new(
            self.text_per_line as usize,
            self.tags_per_line.map(|limit| limit as usize),
        ))
    }
}
