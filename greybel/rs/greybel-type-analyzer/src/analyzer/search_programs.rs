use std::borrow::Cow;

use greybel_core::{Ast, LiteralValue, NodeKind, Position, Span};
use greybel_documents::{ImportKind, SourceFile, Uri};
use greybel_symbols::annotations::TAG_PREFIX;
use rustc_hash::{FxHashMap, FxHashSet};

use super::Analyzer;
use crate::analysis::Analysis;
use crate::annotation::type_name_at;
use crate::ide::SourceText;
use crate::model::DocumentIndex;

impl<'w> Analyzer<'w> {
    /// The programs that `definition`, `references` and `rename` analyze first for the name at `position`, with the
    /// `new_name` of a rename.
    #[must_use]
    pub fn search_program_uris(
        &self,
        uri: &Uri,
        position: Position,
        new_name: Option<&str>,
    ) -> Vec<Uri> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };

        self.search_roots(file, Self::name_at(ast, offset).as_deref(), new_name)
            .into_iter()
            .map(|root| root.uri(self.workspace.db()).clone())
            .collect()
    }

    /// The analysis of `file` alone, then those of the programs it is part of. A dependent whose code runs in one of
    /// them is skipped: its own analysis would only repeat a part of that program. So is a program whose other files
    /// don't contain `name`: nothing in them can use it. `find_in_context` reads those that may know a type.
    pub(crate) fn analyses_of(
        self,
        file: SourceFile,
        name: Option<&str>,
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        self.analyses_with_names(file, name, None)
    }

    /// Like `analyses_of`, also with the programs that contain `new_name`: there it may be taken.
    pub(crate) fn analyses_with_names(
        self,
        file: SourceFile,
        name: Option<&str>,
        new_name: Option<&str>,
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        self.search_roots(file, name, new_name)
            .into_iter()
            .filter_map(|root| {
                let analysis = self.file_analysis(root)?;

                Some((analysis, analysis.document(file)?))
            })
            .collect()
    }

    fn search_roots(
        self,
        file: SourceFile,
        name: Option<&str>,
        new_name: Option<&str>,
    ) -> Vec<SourceFile> {
        let mut roots = vec![file];
        let dependents = self.dependent_files(file);

        let Some(name) = name else {
            let mut program_files = self.collect_program_files(file);

            for root in dependents {
                if !program_files.contains(&root) {
                    program_files.extend(self.collect_program_files(root));
                    roots.push(root);
                }
            }

            return roots;
        };

        let mut program_files = self.collect_analyzed_files(file);
        let mut name_files: FxHashMap<SourceFile, bool> = FxHashMap::default();
        let mut candidates: Vec<(SourceFile, Vec<(SourceFile, bool)>)> = dependents
            .into_iter()
            .map(|root| {
                let files = self
                    .collect_analyzed_files(root)
                    .into_iter()
                    .filter(|&(file, _)| {
                        *name_files.entry(file).or_insert_with(|| {
                            self.can_use_name(file, name)
                                || new_name.is_some_and(|name| self.can_use_name(file, name))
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

                !files.is_empty() && !program_files.contains(&(*root, true))
            });

            let Some(index) = (0..candidates.len())
                .rev()
                .max_by_key(|&index| candidates[index].1.len())
            else {
                return roots;
            };
            let (root, _) = candidates.remove(index);

            program_files.extend(self.collect_analyzed_files(root));
            roots.push(root);
        }
    }

    /// The files that the analysis of `root` reads, each with whether its code runs there. Of an `#include type` it
    /// reads only the types.
    fn collect_analyzed_files(self, root: SourceFile) -> FxHashSet<(SourceFile, bool)> {
        let run_files = self.collect_program_files(root).into_iter();
        let read_files = self
            .collect_files_below(root, ImportKind::is_dependency)
            .into_iter();

        run_files
            .map(|file| (file, true))
            .chain(read_files.map(|file| (file, false)))
            .collect()
    }

    /// The name at `offset`, or the value of the string there: a key such as `"max-level"` is one name.
    pub(crate) fn name_at(ast: &Ast, offset: u32) -> Option<Cow<'_, str>> {
        let string = ast
            .path_at(offset)
            .last()
            .and_then(|&node| match ast.kind(node) {
                NodeKind::Literal(literal) => match literal.value {
                    LiteralValue::String(text) => Some(ast.read(text)),
                    _ => None,
                },
                _ => None,
            });

        string.or_else(|| {
            SourceText::new(ast.source())
                .name_at(offset as usize)
                .map(Cow::Borrowed)
        })
    }

    /// Whether `name` occurs in `file` other than in the text of a comment or as a part of a string.
    pub(crate) fn can_use_name(self, file: SourceFile, name: &str) -> bool {
        let db = self.workspace.db();
        let Some(text) = file.text(db) else {
            return false;
        };
        let source = SourceText::new(text);
        let written_name = name.replace('"', "\"\"");
        let mut places = source.find_name(&written_name).peekable();

        if places.peek().is_none() {
            return false;
        }

        let Some(ast) = file.parse(db).ast() else {
            return true;
        };
        let strings: Vec<(Span, bool)> = ast
            .nodes()
            .iter()
            .filter_map(|(_, node)| match &node.kind {
                NodeKind::Literal(literal) => match literal.value {
                    LiteralValue::String(text) => Some((text.span(), ast.read(text) == name)),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let string_at = |offset: usize| {
            strings
                .iter()
                .find(|(span, _)| span.start as usize <= offset && offset < span.end as usize)
        };

        places.any(|place| match string_at(place) {
            Some(&(_, is_name)) => is_name,
            None => !Self::is_in_plain_comment(ast, place),
        })
    }

    /// Whether `offset` is in a comment on a line without a tag such as `@param`, and is not a type there. An import
    /// written as `//import` is not a comment.
    fn is_in_plain_comment(ast: &Ast, offset: usize) -> bool {
        let Ok(offset) = u32::try_from(offset) else {
            return false;
        };
        let is_comment = ast
            .comments
            .iter()
            .any(|comment| comment.span.start <= offset && offset < comment.span.end);

        is_comment
            && !SourceText::new(ast.source())
                .line_at(offset as usize)
                .contains(TAG_PREFIX)
            && type_name_at(ast, offset).is_none()
    }

    /// Direct and indirect importers of `file`, those no file runs first: their programs cover most of the others.
    fn dependent_files(self, file: SourceFile) -> Vec<SourceFile> {
        let importers = self.importers(ImportKind::runs_code);
        let (roots, others): (Vec<Uri>, Vec<Uri>) = self
            .dependent_uris(file.uri(self.workspace.db()), ImportKind::is_dependency)
            .into_iter()
            .partition(|dependent| !importers.contains_key(dependent));

        roots
            .iter()
            .chain(&others)
            .filter_map(|dependent| self.workspace.file(dependent))
            .collect()
    }

    /// The files whose code runs in the program of `root`.
    pub(super) fn collect_program_files(self, root: SourceFile) -> FxHashSet<SourceFile> {
        self.collect_files_below(root, ImportKind::runs_code)
    }

    pub(super) fn collect_files_below(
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
