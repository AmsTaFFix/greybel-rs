use greybel_core::{Ast, ColumnSettings, Dialect, Range, Span};
use greybel_documents::{SourceFile, Uri};

use super::{CodeAction, FixContext};
use crate::analyzer::Analyzer;
use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::ide::{DocumentSymbol, RelativePath, SymbolKind, TextEdit, WorkspaceEdit};

struct Insertion {
    range: Range,
    leading_newline: bool,
}

impl Insertion {
    fn from_directives(ast: &Ast, directives: impl Iterator<Item = Span>) -> Self {
        let source = ast.source();
        let end = directives.map(|span| span.end as usize).max();
        let (offset, leading_newline) = match end {
            None => (0, false),
            Some(end) => match source[end..].find('\n') {
                Some(newline) => (end + newline + 1, false),
                None => (source.len(), true),
            },
        };
        let offset = u32::try_from(offset).expect("value fits the target integer type");

        Self {
            range: ast
                .lines()
                .range(Span::empty(offset), ColumnSettings::default()),
            leading_newline,
        }
    }

    fn import_edit(&self, uri: &Uri, directive: &str) -> WorkspaceEdit {
        let new_text = if self.leading_newline {
            format!("\n{directive}")
        } else {
            format!("{directive}\n")
        };

        WorkspaceEdit::from_file(
            uri,
            vec![TextEdit {
                range: self.range,
                new_text,
            }],
        )
    }
}

pub(super) struct AddInclude;

impl AddInclude {
    pub(super) fn actions(context: &FixContext<'_>, diagnostics: &[Diagnostic]) -> Vec<CodeAction> {
        let unresolved_diagnostics: Vec<&Diagnostic> = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.kind == DiagnosticKind::UnresolvedReference)
            .collect();
        let FixContext {
            analyzer,
            uri,
            file,
            ast,
        } = *context;
        let dialect = analyzer.dialect();
        let db = analyzer.workspace().db();

        if dialect == Dialect::MiniScript || unresolved_diagnostics.is_empty() {
            return Vec::new();
        }

        let candidates = Self::candidates(analyzer, file);
        let insertion = Insertion::from_directives(
            ast,
            file.imports(db)
                .dependencies()
                .map(|import| ast.span(import.node)),
        );
        let mut actions = Vec::new();

        for diagnostic in unresolved_diagnostics {
            let Some(name) = Analyzer::text_in(ast, diagnostic.range) else {
                continue;
            };

            for (candidate, definitions) in &candidates {
                if !definitions.iter().any(|definition| definition == name) {
                    continue;
                }

                let Some(relative) = RelativePath::resolve(uri, candidate) else {
                    continue;
                };
                let mut directives = vec![(format!("#include \"{relative}\";"), true)];

                if dialect == Dialect::GreyScript {
                    directives.push((format!("import_code(\"{relative}\")"), false));
                }

                for (directive, is_preferred_action) in directives {
                    actions.push(CodeAction {
                        title: format!("Add {directive}"),
                        diagnostic: diagnostic.clone(),
                        edit: insertion.import_edit(uri, &directive),
                        is_preferred_action,
                    });
                }
            }
        }

        actions
    }

    fn candidates(analyzer: Analyzer<'_>, file: SourceFile) -> Vec<(Uri, Vec<String>)> {
        let workspace = analyzer.workspace();
        let db = workspace.db();
        let documents: Vec<&Uri> = analyzer
            .file_analysis(file)
            .map(|analysis| {
                analysis
                    .documents()
                    .iter()
                    .map(|document| document.uri(db))
                    .collect()
            })
            .unwrap_or_default();
        let dependents = analyzer.dependent_uris(file.uri(db), |_| true);
        let is_candidate = |other: &Uri| !documents.contains(&other) && !dependents.contains(other);
        let is_definition =
            |kind: SymbolKind| matches!(kind, SymbolKind::Variable | SymbolKind::Function);
        let resident = workspace
            .files()
            .filter(|other| is_candidate(other.uri(db)))
            .filter_map(|other| {
                let ast = other.parse(db).ast()?;
                let definitions = DocumentSymbol::from_ast(ast)
                    .into_iter()
                    .filter(|symbol| is_definition(symbol.kind))
                    .map(|symbol| symbol.name)
                    .collect();

                Some((other.uri(db).clone(), definitions))
            });
        let sidx_candidates = analyzer
            .sidx()
            .filter(|(other, _)| is_candidate(other))
            .map(|(other, file_index)| {
                let definitions = file_index
                    .symbols()
                    .iter()
                    .filter(|symbol| symbol.container.is_none() && is_definition(symbol.kind))
                    .map(|symbol| symbol.name.to_string())
                    .collect();

                (other.clone(), definitions)
            });
        let mut candidates: Vec<(Uri, Vec<String>)> = resident.chain(sidx_candidates).collect();

        candidates.sort_by(|a, b| a.0.cmp(&b.0));

        candidates
    }
}
