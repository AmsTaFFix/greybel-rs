use std::fmt::Write as _;

use greybel_core::{Position, Range};
use greybel_documents::Uri;
use greybel_type_analyzer::CodeAction;

use super::CodeProject;

pub struct FixList {
    pub actions: Vec<CodeAction>,
}

impl FixList {
    pub fn new(project: &CodeProject, uri: &Uri, line: Option<u32>) -> Self {
        let range = match line {
            Some(line) => Range::new(Position::new(line, 1), Position::new(line, u32::MAX)),
            None => Range::new(Position::new(1, 1), Position::new(u32::MAX, u32::MAX)),
        };
        let mut actions = project.analyzer().code_actions(uri, range);

        actions.sort_by_key(|action| {
            (
                action.diagnostic.range.start.line,
                action.diagnostic.range.start.character,
            )
        });

        Self { actions }
    }

    pub fn format_text(&self, uri: &Uri) -> String {
        let mut text = String::new();

        for (index, action) in self.actions.iter().enumerate() {
            let preference_note = if action.is_preferred_action {
                " (preferred)"
            } else {
                ""
            };

            let _ = writeln!(
                text,
                "{}. {}{preference_note} for {}: {}",
                index + 1,
                action.title,
                CodeProject::format_place(uri, action.diagnostic.range.start),
                action.diagnostic.message
            );
        }

        text
    }
}
