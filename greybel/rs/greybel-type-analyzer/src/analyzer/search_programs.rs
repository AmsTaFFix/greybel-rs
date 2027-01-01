use greybel_core::Position;
use greybel_documents::{ImportKind, SourceFile, Uri};
use rustc_hash::{FxHashMap, FxHashSet};

use super::Analyzer;
use crate::analysis::Analysis;
use crate::ide::SourceText;
use crate::model::DocumentIndex;

impl<'w> Analyzer<'w> {
    /// The programs that `definition`, `references` and `rename` analyze first for the name at `position`.
    #[must_use]
    pub fn search_program_uris(&self, uri: &Uri, position: Position) -> Vec<Uri> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };
        let name = SourceText::new(ast.source()).name_at(offset as usize);

        self.search_roots(file, name)
            .into_iter()
            .map(|root| root.uri(self.workspace.db()).clone())
            .collect()
    }

    /// The analysis of `file` alone, then those of the programs it is part of. A dependent whose code runs in one of
    /// them is skipped: its own analysis would only repeat a part of that program. So is a program whose other files
    /// don't contain `name`: nothing in them can use it.
    pub(crate) fn analyses_of(
        self,
        file: SourceFile,
        name: Option<&str>,
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        self.search_roots(file, name)
            .into_iter()
            .filter_map(|root| {
                let analysis = self.file_analysis(root)?;

                Some((analysis, analysis.document(file)?))
            })
            .collect()
    }

    fn search_roots(self, file: SourceFile, name: Option<&str>) -> Vec<SourceFile> {
        let mut program_files = self.collect_program_files(file);
        let mut roots = vec![file];
        let dependents = self.dependent_files(file);

        let Some(name) = name else {
            for root in dependents {
                if !program_files.contains(&root) {
                    program_files.extend(self.collect_program_files(root));
                    roots.push(root);
                }
            }

            return roots;
        };

        let db = self.workspace.db();
        let mut name_files: FxHashMap<SourceFile, bool> = FxHashMap::default();
        let mut candidates: Vec<(SourceFile, Vec<SourceFile>)> = dependents
            .into_iter()
            .map(|root| {
                let files = self
                    .collect_files_below(root, |_| true)
                    .into_iter()
                    .filter(|&file| {
                        *name_files.entry(file).or_insert_with(|| {
                            file.text(db)
                                .as_ref()
                                .is_some_and(|text| SourceText::new(text).contains_name(name))
                        })
                    })
                    .collect();

                (root, files)
            })
            .collect();

        // The program with the most of these files comes first: it usually leaves few for the others.
        loop {
            candidates.retain_mut(|(root, files)| {
                files.retain(|file| !program_files.contains(file));

                !files.is_empty() && !program_files.contains(root)
            });

            let Some(index) = (0..candidates.len())
                .rev()
                .max_by_key(|&index| candidates[index].1.len())
            else {
                return roots;
            };
            let (root, _) = candidates.remove(index);

            program_files.extend(self.collect_program_files(root));
            roots.push(root);
        }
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

    /// The files whose code runs in the program of `root`.
    fn collect_program_files(self, root: SourceFile) -> FxHashSet<SourceFile> {
        self.collect_files_below(root, ImportKind::runs_code)
    }

    fn collect_files_below(
        self,
        root: SourceFile,
        include: impl Fn(ImportKind) -> bool,
    ) -> FxHashSet<SourceFile> {
        let db = self.workspace.db();
        let mut files: FxHashSet<SourceFile> = FxHashSet::from_iter([root]);
        let mut stack = vec![root];

        while let Some(file) = stack.pop() {
            for &(kind, target) in file.resolved_imports(db) {
                if include(kind) && files.insert(target) {
                    stack.push(target);
                }
            }
        }

        files
    }
}
