#![allow(dead_code)]

pub mod assignments;
pub mod call_hierarchy;
pub mod code_actions;
pub mod custom_types;
pub mod diagnostics;
pub mod doc;
pub mod documents;
pub mod features;
pub mod ignores;
pub mod import_path;
pub mod import_references;
pub mod infer;
pub mod inlay;
pub mod instances;
pub mod keywords;
pub mod member_references;
pub mod move_member;
pub mod overrides;
pub mod programs;
pub mod ranges;
pub mod script_window;
pub mod shared_calls;
pub mod shared_modules;
pub mod trusted_declarations;
pub mod type_definition;
pub mod type_expr;
pub mod type_members;
pub mod type_refinement;
pub mod type_scope;
pub mod unreachable;
pub mod workspace;

use greybel_core::Position;
use greybel_type_analyzer::{Analysis, Analyzer, Database, Dialect, ScopeId, Uri, Workspace};

pub const PATH: &str = "/main.src";

pub fn uri(path: &str) -> Uri {
    Uri::memory(path)
}

pub fn new_workspace(dialect: Dialect) -> Workspace<Database> {
    Workspace::with_database(Database::default(), Analyzer::document_options(dialect))
}

pub fn with_document(dialect: Dialect, source: &str) -> Workspace<Database> {
    let mut workspace = new_workspace(dialect);

    workspace.set_file(&uri(PATH), source);

    workspace
}

pub fn globals(dialect: Dialect, source: &str, names: &[&str]) -> Vec<String> {
    globals_in(&with_document(dialect, source), PATH, names)
}

pub fn globals_in(workspace: &Workspace<Database>, path: &str, names: &[&str]) -> Vec<String> {
    let analysis = Analyzer::new(workspace)
        .analysis(&uri(path))
        .unwrap_or_else(|| panic!("{path} is loaded"));

    names.iter().map(|name| global(analysis, name)).collect()
}

pub fn main_global(workspace: &Workspace<Database>, name: &str) -> String {
    globals_in(workspace, PATH, &[name]).remove(0)
}

pub fn global(analysis: &Analysis, name: &str) -> String {
    let ty = analysis
        .global_type(name)
        .unwrap_or_else(|| panic!("no global `{name}`"));

    analysis.display(ty).to_string()
}

pub fn locals(analysis: &Analysis, index: usize, names: &[&str]) -> Vec<String> {
    let function = analysis.model().functions().nth(index).expect("a function");
    let scope = ScopeId::Function(function);

    names
        .iter()
        .map(|name| {
            let ty = analysis
                .variable_type(scope, name)
                .unwrap_or_else(|| panic!("no local `{name}`"));

            analysis.display(ty).to_string()
        })
        .collect()
}

pub fn miniscript_globals(source: &str, names: &[&str]) -> Vec<String> {
    globals(Dialect::MiniScript, source, names)
}

pub fn greyscript_globals(source: &str, names: &[&str]) -> Vec<String> {
    globals(Dialect::GreyScript, source, names)
}

/// `|` marks a position and `||` is a literal `|`.
pub fn parse_markers(source: &str) -> (String, Vec<Position>) {
    let mut text = String::new();
    let mut positions = Vec::new();
    let (mut line, mut column) = (1, 1);

    let mut characters = source.chars().peekable();

    while let Some(c) = characters.next() {
        if c == '|' && characters.next_if_eq(&'|').is_none() {
            positions.push(Position::new(line, column));
            continue;
        }

        text.push(c);

        if c == '\n' {
            line += 1;
            column = 1;
        } else {
            column += u32::try_from(c.len_utf16()).expect("value fits the target integer type");
        }
    }

    (text, positions)
}
