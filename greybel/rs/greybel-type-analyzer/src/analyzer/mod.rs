mod diagnostic_cache;
mod entries;
mod graph;

pub use diagnostic_cache::DiagnosticCache;
use greybel_core::{Ast, ColumnSettings, Dialect, ParserOptions, Position, Range, Span};
use greybel_documents::{DocumentOptions, ImportKind, SourceFile, Uri, Workspace};
use rustc_hash::FxHashSet;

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

    pub(crate) fn ide_contexts(
        self,
        uri: &Uri,
        position: Position,
    ) -> Vec<(SourceFile, Context<'w>)> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };

        self.entry_analyses(file)
            .into_iter()
            .map(|(entry, analysis, document)| {
                (entry, Context::new(ast, analysis, document, offset))
            })
            .collect()
    }

    /// The analysis of `file` alone, then those of the programs it is part of. A dependent whose code runs in one of
    /// them is skipped: its own analysis would only repeat a part of that program.
    pub(crate) fn analyses_of(self, file: SourceFile) -> Vec<(&'w Analysis, DocumentIndex)> {
        let mut program_files: FxHashSet<SourceFile> = FxHashSet::default();
        let mut analyses = Vec::new();
        let dependents = self.dependent_files(file);

        for candidate_root in std::iter::once(file).chain(dependents) {
            if program_files.contains(&candidate_root) {
                continue;
            }

            let Some(analysis) = self.file_analysis(candidate_root) else {
                continue;
            };
            let Some(document) = analysis.document(file) else {
                continue;
            };

            self.collect_program_files(candidate_root, analysis, &mut program_files);
            analyses.push((analysis, document));
        }

        analyses
    }

    /// Direct and indirect importers of `file`, those no file runs first: their programs cover most of the others.
    fn dependent_files(self, file: SourceFile) -> Vec<SourceFile> {
        let importers = self.importers(ImportKind::runs_code);
        let (roots, others): (Vec<Uri>, Vec<Uri>) = self
            .dependent_uris(file.uri(self.workspace.db()))
            .into_iter()
            .partition(|dependent| !importers.contains_key(dependent));

        roots
            .iter()
            .chain(&others)
            .filter_map(|dependent| self.workspace.file(dependent))
            .collect()
    }

    /// Adds the files whose code runs in the program of `root`. `analysis` also has files read only for their types.
    fn collect_program_files(
        self,
        root: SourceFile,
        analysis: &Analysis,
        program_files: &mut FxHashSet<SourceFile>,
    ) {
        let db = self.workspace.db();
        let documents: FxHashSet<SourceFile> = analysis.documents().iter().copied().collect();
        let mut files: FxHashSet<SourceFile> = FxHashSet::from_iter([root]);
        let mut stack = vec![root];

        while let Some(file) = stack.pop() {
            for &(kind, target) in file.resolved_imports(db) {
                if kind.runs_code() && documents.contains(&target) && files.insert(target) {
                    stack.push(target);
                }
            }
        }

        program_files.extend(files);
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
