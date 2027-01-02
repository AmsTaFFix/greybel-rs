mod context_programs;
mod diagnostic_cache;
mod entries;
mod graph;
mod parallel;
mod search_programs;

pub(crate) use context_programs::{ContextSearch, TypedPlace};
pub use diagnostic_cache::DiagnosticCache;
use greybel_core::{Ast, ColumnSettings, Dialect, ParserOptions, Position, Range, Span};
use greybel_documents::{DocumentOptions, SourceFile, Uri, Workspace};
pub(crate) use search_programs::ProgramSearch;

use crate::analysis::Analysis;
use crate::database::{AnalysisSource, CommentSource, Database};
use crate::diagnostic::Diagnostic;
use crate::ide::{Context, Location};
use crate::model::DocumentIndex;
use crate::sidx::WorkspaceIndex;

#[derive(Clone, Copy)]
pub struct Analyzer<'w> {
    workspace: &'w Workspace<Database>,
    sidx: Option<&'w WorkspaceIndex>,
}

impl<'w> Analyzer<'w> {
    /// Few enough to analyze at the same time on most machines.
    const MAX_TYPE_PROGRAMS: usize = 8;

    #[must_use]
    pub fn new(workspace: &'w Workspace<Database>) -> Self {
        Self {
            workspace,
            sidx: None,
        }
    }

    /// Uses indexed imports and symbols for files without text in `workspace`.
    #[must_use]
    pub fn with_sidx(workspace: &'w Workspace<Database>, sidx: &'w WorkspaceIndex) -> Self {
        Self {
            workspace,
            sidx: Some(sidx),
        }
    }

    #[must_use]
    pub fn document_options(dialect: Dialect) -> DocumentOptions {
        DocumentOptions {
            parser: ParserOptions::new(dialect),
            unsafe_mode: true,
            ..DocumentOptions::default()
        }
    }

    #[must_use]
    pub fn workspace(&self) -> &'w Workspace<Database> {
        self.workspace
    }

    #[must_use]
    pub fn analysis(&self, uri: &Uri) -> Option<&'w Analysis> {
        self.file_analysis(self.workspace.file(uri)?)
    }

    #[must_use]
    pub fn diagnostics(&self, uri: &Uri) -> Vec<Diagnostic> {
        self.all_diagnostics(uri)
            .into_iter()
            .filter(|diagnostic| diagnostic.kind.is_enabled_by_default())
            .collect()
    }

    #[must_use]
    pub fn all_diagnostics(&self, uri: &Uri) -> Vec<Diagnostic> {
        self.collect_diagnostics(uri, |file| {
            self.merge_diagnostics(&self.entry_analyses(file))
        })
    }

    #[must_use]
    pub fn all_program_diagnostics(&self, uri: &Uri, programs: &[Uri]) -> Vec<Diagnostic> {
        self.all_root_diagnostics(uri, programs, &[])
    }

    #[must_use]
    pub fn all_root_diagnostics(
        &self,
        uri: &Uri,
        programs: &[Uri],
        modules: &[Uri],
    ) -> Vec<Diagnostic> {
        self.collect_diagnostics(uri, |file| {
            self.merge_diagnostics(&self.root_analyses(
                file,
                self.collect_files(programs),
                self.collect_files(modules),
            ))
        })
    }

    /// `all_root_diagnostics` read from `cache`; roots without an entry for `uri` are skipped, or `uri` is analyzed
    /// alone if none match.
    #[must_use]
    pub fn all_root_diagnostics_from_cache(
        &self,
        cache: &DiagnosticCache,
        uri: &Uri,
        programs: &[Uri],
        modules: &[Uri],
    ) -> Vec<Diagnostic> {
        self.collect_diagnostics(uri, |file| {
            self.merge_root_diagnostics(
                &self.root_diagnostic_entries(cache, file, programs, modules),
            )
        })
    }

    #[must_use]
    pub fn split_module_roots(programs: Vec<Uri>, entries: &[Uri]) -> (Vec<Uri>, Vec<Uri>) {
        if entries.is_empty() {
            return (programs, Vec::new());
        }

        programs
            .into_iter()
            .partition(|program| entries.contains(program))
    }

    fn collect_diagnostics(
        self,
        uri: &Uri,
        analysis_diagnostics: impl FnOnce(SourceFile) -> Vec<Diagnostic>,
    ) -> Vec<Diagnostic> {
        let Some(file) = self.workspace.file(uri) else {
            return Vec::new();
        };
        let parse = file.parse(self.workspace.db());
        let Some(ast) = parse.ast() else {
            return Vec::new();
        };

        let ignores = &file.comments(self.workspace.db()).ignores;

        parse
            .errors()
            .iter()
            .map(|error| Diagnostic::from_parse_error(error, ast.lines()))
            .chain(analysis_diagnostics(file))
            .chain(self.collect_environment_diagnostics(file, ast))
            .filter(|diagnostic| !ignores.ignores(diagnostic))
            .chain(ignores.invalid.iter().cloned())
            .collect()
    }

    #[must_use]
    pub fn dialect(&self) -> Dialect {
        self.workspace.options().parser.dialect
    }

    pub(crate) fn file_analysis(self, file: SourceFile) -> Option<&'w Analysis> {
        let db = self.workspace.db();

        file.text(db).as_ref()?;

        file.analysis(db).as_ref()
    }

    /// `file_analysis` for types and diagnostics, which can lack some references.
    pub(crate) fn type_analysis(self, file: SourceFile) -> Option<&'w Analysis> {
        let db = self.workspace.db();

        file.text(db).as_ref()?;

        file.type_analysis(db)
    }

    pub(crate) fn module_file_analysis(self, file: SourceFile) -> Option<&'w Analysis> {
        let db = self.workspace.db();

        file.text(db).as_ref()?;

        file.module_analysis(db).as_ref()
    }

    pub(crate) fn locate(
        self,
        uri: &Uri,
        position: Position,
    ) -> Option<(SourceFile, &'w Ast, u32)> {
        let file = self.workspace.file(uri)?;
        let ast = file.parse(self.workspace.db()).ast()?;
        let offset = ast.lines().offset(position, ColumnSettings::default())?;

        Some((file, ast, offset))
    }

    /// The contexts at `position` in the programs of `type_roots`.
    pub(crate) fn ide_type_contexts(
        self,
        uri: &Uri,
        position: Position,
    ) -> Vec<(SourceFile, Context<'w>)> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };

        self.type_analyses(file)
            .into_iter()
            .map(|(entry, analysis, document)| {
                (entry, Context::new(ast, analysis, document, offset))
            })
            .collect()
    }

    /// The analyses of `type_roots(file)`: one program running `file`, and some others as well when `file`
    /// leaves a variable unresolved.
    pub(crate) fn type_analyses(
        self,
        file: SourceFile,
    ) -> Vec<(SourceFile, &'w Analysis, DocumentIndex)> {
        self.root_analyses(file, self.type_roots(file), Vec::new())
    }

    pub(crate) fn text_in(ast: &Ast, range: Range) -> Option<&str> {
        let lines = ast.lines();
        let start = lines.offset(range.start, ColumnSettings::default())? as usize;
        let end = lines.offset(range.end, ColumnSettings::default())? as usize;

        ast.source().get(start..end)
    }

    pub(crate) fn range(ast: &Ast, span: Span) -> Range {
        ast.lines().range(span, ColumnSettings::default())
    }

    pub(crate) fn sort_locations(mut locations: Vec<Location>) -> Vec<Location> {
        locations.sort_by(|a, b| (&a.uri, a.range.start).cmp(&(&b.uri, b.range.start)));
        locations.dedup();

        locations
    }
}

#[cfg(test)]
#[path = "tests/compare_programs.rs"]
mod compare_programs;
