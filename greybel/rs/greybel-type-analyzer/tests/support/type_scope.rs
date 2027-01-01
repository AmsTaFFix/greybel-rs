use greybel_core::Position;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Analyzer, Database, DiagnosticKind, Dialect, Workspace};

use super::{parse_markers, uri};

/// `|` marks a position.
pub fn load_files(files: &[(&str, &str)]) -> (Workspace<Database>, Vec<(String, Position)>) {
    let mut positions = Vec::new();
    let files: Vec<(String, String)> = files
        .iter()
        .map(|&(path, source)| {
            let (text, marks) = parse_markers(source);

            positions.extend(marks.into_iter().map(|mark| (path.to_owned(), mark)));

            (path.to_owned(), text)
        })
        .collect();
    let provider: MemoryProvider = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let workspace = super::workspace::load(Dialect::Greybel, &provider, &["/main.src"]);

    (workspace, positions)
}

pub fn hover_texts(
    workspace: &Workspace<Database>,
    positions: &[(String, Position)],
) -> Vec<String> {
    positions
        .iter()
        .map(|(path, position)| {
            Analyzer::new(workspace)
                .hover(&uri(path), *position)
                .map(|hover| hover.text)
                .unwrap_or_default()
        })
        .collect()
}

pub fn hover_types(
    workspace: &Workspace<Database>,
    positions: &[(String, Position)],
) -> Vec<String> {
    hover_texts(workspace, positions)
        .into_iter()
        .map(|text| match text.split_once(" {\n") {
            Some((head, _)) => head.to_owned(),
            None => text,
        })
        .collect()
}

pub fn declaration_errors(workspace: &Workspace<Database>, path: &str) -> Vec<(u32, String)> {
    Analyzer::new(workspace)
        .diagnostics(&uri(path))
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::DuplicateDeclaration)
        .map(|diagnostic| (diagnostic.range.start.line, diagnostic.message))
        .collect()
}

pub fn messages_with_code(
    workspace: &Workspace<Database>,
    path: &str,
    code: &str,
) -> Vec<(u32, String)> {
    Analyzer::new(workspace)
        .diagnostics(&uri(path))
        .into_iter()
        .filter(|diagnostic| diagnostic.kind.code() == code)
        .map(|diagnostic| (diagnostic.range.start.line, diagnostic.message))
        .collect()
}

pub fn annotation_reports(workspace: &Workspace<Database>, path: &str) -> Vec<String> {
    Analyzer::new(workspace)
        .diagnostics(&uri(path))
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::InvalidAnnotation)
        .map(|diagnostic| {
            let start = diagnostic.range.start;

            format!("{}:{} {}", start.line, start.character, diagnostic.message)
        })
        .collect()
}
