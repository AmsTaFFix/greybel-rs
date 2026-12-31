use std::collections::{BTreeMap, HashMap};

use gen_lsp_types as lsp;
use greybel_type_analyzer::{CodeAction, TextEdit, WorkspaceEdit};

use super::ToLsp;

impl ToLsp for TextEdit {
    type Output = lsp::TextEdit;

    fn to_lsp(&self) -> lsp::TextEdit {
        lsp::TextEdit {
            range: self.range.to_lsp(),
            new_text: self.new_text.clone(),
        }
    }
}

impl ToLsp for WorkspaceEdit {
    type Output = lsp::WorkspaceEdit;

    fn to_lsp(&self) -> lsp::WorkspaceEdit {
        let changes: HashMap<lsp::Uri, Vec<lsp::TextEdit>> = self
            .changes
            .iter()
            .map(|(source, edits)| (source.to_lsp(), edits.iter().map(ToLsp::to_lsp).collect()))
            .collect();

        lsp::WorkspaceEdit {
            changes: Some(changes),
            ..lsp::WorkspaceEdit::default()
        }
    }
}

pub(crate) struct AnnotatedWorkspaceEdit<'a>(pub &'a WorkspaceEdit);

impl AnnotatedWorkspaceEdit<'_> {
    const POSSIBLE_USE: &'static str = "possible-use";
}

impl ToLsp for AnnotatedWorkspaceEdit<'_> {
    type Output = lsp::WorkspaceEdit;

    fn to_lsp(&self) -> lsp::WorkspaceEdit {
        let WorkspaceEdit {
            changes,
            possible_changes,
            ..
        } = self.0;
        let mut files: BTreeMap<_, Vec<lsp::Edit>> = BTreeMap::new();

        for (source, edits) in changes {
            files
                .entry(source)
                .or_default()
                .extend(edits.iter().map(|edit| lsp::Edit::TextEdit(edit.to_lsp())));
        }

        for (source, edits) in possible_changes {
            files
                .entry(source)
                .or_default()
                .extend(edits.iter().map(|edit| {
                    lsp::Edit::AnnotatedTextEdit(lsp::AnnotatedTextEdit {
                        annotation_id: Self::POSSIBLE_USE.to_owned(),
                        text_edit: edit.to_lsp(),
                    })
                }));
        }

        let document_changes = files
            .into_iter()
            .map(|(source, edits)| {
                lsp::DocumentChange::TextDocumentEdit(lsp::TextDocumentEdit {
                    text_document: lsp::OptionalVersionedTextDocumentIdentifier {
                        version: None,
                        text_document_identifier: lsp::TextDocumentIdentifier {
                            uri: source.to_lsp(),
                        },
                    },
                    edits,
                })
            })
            .collect();
        let annotation = lsp::ChangeAnnotation {
            label: "Possible uses".to_owned(),
            needs_confirmation: Some(true),
            description: Some(
                "The receiver's type is unknown, so this may be another map's member.".to_owned(),
            ),
        };

        lsp::WorkspaceEdit {
            document_changes: Some(document_changes),
            change_annotations: Some(HashMap::from([(Self::POSSIBLE_USE.to_owned(), annotation)])),
            ..lsp::WorkspaceEdit::default()
        }
    }
}

impl ToLsp for CodeAction {
    type Output = lsp::CodeAction;

    fn to_lsp(&self) -> lsp::CodeAction {
        lsp::CodeAction {
            title: self.title.clone(),
            kind: Some(lsp::CodeActionKind::QuickFix),
            diagnostics: Some(vec![self.diagnostic.to_lsp()]),
            is_preferred: Some(self.is_preferred_action),
            edit: Some(self.edit.to_lsp()),
            ..lsp::CodeAction::default()
        }
    }
}
