use std::collections::VecDeque;
use std::collections::hash_map::Entry;
use std::hash::{DefaultHasher, Hash, Hasher};

use greybel_core::{Dialect, Keyword, Span};
use greybel_documents::SourceFile;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::analysis::Analysis;
use crate::api::Api;
use crate::database::{CommentSource, Db};
use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::infer::{Document, Inference};
use crate::input_hash::InputHashSource;
use crate::model::DocumentIndex;

pub(crate) struct Program {
    documents: Vec<SourceFile>,
    index: FxHashMap<SourceFile, DocumentIndex>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RootKind {
    Program,
    Module,
}

impl Program {
    pub(crate) fn new(db: &dyn Db, file: SourceFile) -> Self {
        let mut program = Self {
            documents: vec![file],
            index: FxHashMap::from_iter([(file, 0)]),
        };
        let mut next = 0;

        while let Some(&document) = program.documents.get(next) {
            next += 1;
            for &(kind, target) in document.resolved_imports(db) {
                let exists = target.text(db).is_some() && target.parse(db).ast().is_some();

                if kind.is_dependency() && exists && !program.index.contains_key(&target) {
                    let index = DocumentIndex::try_from(program.documents.len())
                        .expect("fewer than 2^32 documents");

                    program.index.insert(target, index);
                    program.documents.push(target);
                }
            }
        }

        program
    }

    /// A program of these files alone.
    pub(crate) fn from_files(documents: Vec<SourceFile>) -> Self {
        let index = documents.iter().copied().zip(0..).collect();

        Self { documents, index }
    }

    pub(crate) fn files(&self) -> &[SourceFile] {
        &self.documents
    }

    pub(crate) fn into_files(self) -> Vec<SourceFile> {
        self.documents
    }

    pub(crate) fn contains(&self, file: SourceFile) -> bool {
        self.index.contains_key(&file)
    }

    pub(crate) fn api(&self, db: &dyn Db) -> Api {
        Api::new(self.documents[0].project(db).options(db).parser.dialect)
    }

    /// `None` if a file has no syntax tree.
    pub(crate) fn inputs<'a>(&self, db: &'a dyn Db) -> Option<Vec<Document<'a>>> {
        self.documents
            .iter()
            .map(|&document| {
                let links = document.links(db);
                let dependencies = document
                    .imports(db)
                    .dependencies()
                    .filter_map(|import| {
                        let target = self.index.get(links.get(&import.target)?)?;

                        Some((import.node, (import.kind, *target)))
                    })
                    .collect();

                Some(Document {
                    uri: document.uri(db).clone(),
                    ast: document.parse(db).ast()?,
                    comments: document.comments(db),
                    dependencies,
                })
            })
            .collect()
    }

    /// Must cover every input of `analyze` except `root_kind`, which is part of the `DiagnosticCache` key.
    pub(crate) fn program_hash(&self, db: &dyn Db) -> u64 {
        let mut hasher = DefaultHasher::new();

        for &document in &self.documents {
            (document, document.input_hash(db)).hash(&mut hasher);
        }

        hasher.finish()
    }

    pub(crate) fn analyze(
        self,
        db: &dyn Db,
        root_kind: RootKind,
        is_interrupted: &dyn Fn() -> bool,
    ) -> Option<Analysis> {
        let mut analysis =
            Inference::run(self.inputs(db)?, self.api(db), root_kind, is_interrupted)?;

        self.add_file_diagnostics(db, &mut analysis, 0..self.documents.len());
        analysis.set_documents(self.documents);

        Some(analysis)
    }

    /// Adds the diagnostics that don't come from inference, and limits their number.
    pub(crate) fn add_file_diagnostics(
        &self,
        db: &dyn Db,
        analysis: &mut Analysis,
        documents: impl Iterator<Item = usize>,
    ) {
        let cyclic_files = self.files_between_cycles(db);

        for index in documents {
            let document = self.documents[index];
            let index = DocumentIndex::try_from(index).expect("value fits the target integer type");

            analysis.add_diagnostics(index, Self::missing_import_diagnostics(db, document));
            analysis.add_diagnostics(
                index,
                self.cyclic_import_diagnostics(db, document, &cyclic_files),
            );
            analysis.add_diagnostics(index, Self::ignored_import_code_diagnostics(db, document));

            let ignores = &document.comments(db).ignores;

            analysis.limit_diagnostics(index, |diagnostic| ignores.ignores(diagnostic));
        }
    }

    /// The files of import cycles and of the paths between them: all that is left without the files that import nothing
    /// and those that nothing imports.
    fn files_between_cycles(&self, db: &dyn Db) -> FxHashSet<SourceFile> {
        let edges: Vec<(SourceFile, SourceFile)> = self
            .documents
            .iter()
            .flat_map(|&file| {
                self.dependencies(db, file)
                    .into_iter()
                    .map(move |dependency| (file, dependency))
            })
            .collect();
        let mut files: FxHashSet<SourceFile> = self.documents.iter().copied().collect();

        loop {
            let count = files.len();
            let inner_edges = edges
                .iter()
                .filter(|(file, dependency)| files.contains(file) && files.contains(dependency));
            let (importers, dependencies): (FxHashSet<SourceFile>, FxHashSet<SourceFile>) =
                inner_edges.copied().unzip();

            files.retain(|file| importers.contains(file) && dependencies.contains(file));

            if files.len() == count {
                return files;
            }
        }
    }

    fn cyclic_import_diagnostics(
        &self,
        db: &dyn Db,
        document: SourceFile,
        cyclic_files: &FxHashSet<SourceFile>,
    ) -> Vec<Diagnostic> {
        if !cyclic_files.contains(&document) {
            return Vec::new();
        }

        let Some(ast) = document.parse(db).ast() else {
            return Vec::new();
        };
        let links = document.links(db);

        document
            .imports(db)
            .dependencies()
            .filter_map(|import| {
                let target = *links.get(&import.target)?;

                if !cyclic_files.contains(&target) {
                    return None;
                }

                let path = self.path_between(db, target, document)?;
                let cycle: Vec<String> = std::iter::once(document)
                    .chain(path)
                    .map(|file| file.uri(db).label())
                    .collect();

                Some(Diagnostic::new(
                    DiagnosticKind::CyclicImport,
                    ast.lines(),
                    ast.span(import.node),
                    format!("Cyclic import: {}.", cycle.join(" -> ")),
                ))
            })
            .collect()
    }

    fn path_between(
        &self,
        db: &dyn Db,
        from: SourceFile,
        to: SourceFile,
    ) -> Option<Vec<SourceFile>> {
        if !self.index.contains_key(&from) {
            return None;
        }

        let mut previous = FxHashMap::from_iter([(from, from)]);
        let mut file_queue = VecDeque::from([from]);

        while let Some(file) = file_queue.pop_front() {
            if file == to {
                let mut path = vec![to];
                let mut current = to;

                while current != from {
                    current = previous[&current];
                    path.push(current);
                }

                path.reverse();

                return Some(path);
            }

            for dependency in self.dependencies(db, file) {
                if let Entry::Vacant(entry) = previous.entry(dependency) {
                    entry.insert(file);
                    file_queue.push_back(dependency);
                }
            }
        }

        None
    }

    fn dependencies(&self, db: &dyn Db, file: SourceFile) -> Vec<SourceFile> {
        let links = file.links(db);

        file.imports(db)
            .dependencies()
            .filter_map(|import| links.get(&import.target).copied())
            .filter(|target| self.index.contains_key(target))
            .collect()
    }

    fn missing_import_diagnostics(db: &dyn Db, document: SourceFile) -> Vec<Diagnostic> {
        let Some(ast) = document.parse(db).ast() else {
            return Vec::new();
        };
        let links = document.links(db);

        document
            .imports(db)
            .iter()
            .filter_map(|import| {
                let target = links.get(&import.target)?;

                target.text(db).is_none().then(|| {
                    Diagnostic::new(
                        DiagnosticKind::MissingImport,
                        ast.lines(),
                        ast.span(import.node),
                        format!("Cannot find the imported file \"{}\".", import.target),
                    )
                })
            })
            .collect()
    }

    fn ignored_import_code_diagnostics(db: &dyn Db, document: SourceFile) -> Vec<Diagnostic> {
        if document.project(db).options(db).parser.dialect == Dialect::MiniScript {
            return Vec::new();
        }

        let Some(ast) = document.parse(db).ast() else {
            return Vec::new();
        };
        let call = format!("{}(", Keyword::ImportCode.as_str());
        let source = ast.source();
        let statements: FxHashSet<u32> = ast
            .native_imports
            .iter()
            .map(|&node| ast.span(node).start)
            .collect();

        source
            .match_indices(&call)
            .filter_map(|(start, _)| {
                let start = u32::try_from(start).ok()?;
                let end = start + u32::try_from(call.len()).ok()?;
                let is_in_comment = source[..start as usize].ends_with("//");

                (!is_in_comment && !statements.contains(&start)).then(|| {
                    Diagnostic::new(
                        DiagnosticKind::IgnoredImportCode,
                        ast.lines(),
                        Span::new(start, end),
                        "Grey Hack imports this \"import_code\" even in comments and strings; only \"import_code\" directly after // is skipped.".to_owned(),
                    )
                })
            })
            .collect()
    }
}
