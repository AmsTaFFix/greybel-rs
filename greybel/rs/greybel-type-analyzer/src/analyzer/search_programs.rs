use std::borrow::Cow;
use std::rc::Rc;

use greybel_core::{Ast, LiteralValue, NodeKind, Position, Span};
use greybel_documents::{ImportKind, SourceFile, Uri};
use greybel_symbols::annotations::TAG_PREFIX;
use greybel_symbols::names::{LOCALS, OUTER};
use rustc_hash::{FxHashMap, FxHashSet};

use super::Analyzer;
use crate::analysis::Analysis;
use crate::annotation::type_name_at;
use crate::diagnostic::DiagnosticKind;
use crate::ide::{Context, SourceText};
use crate::model::DocumentIndex;
use crate::program::RootKind;
use crate::shared_program::SharedProgram;

/// A file and the name to search in its programs.
type SearchKey = (SourceFile, Option<Box<str>>);

/// Finds the programs that a request for one name has to analyze. Keeps what it read of the imports, as the searches of
/// a request ask for many files of the same programs.
pub(crate) struct ProgramSearch<'w> {
    analyzer: Analyzer<'w>,
    importers: FxHashMap<Uri, Vec<Uri>>,
    runners: FxHashMap<Uri, Vec<Uri>>,
    dependents: FxHashMap<SourceFile, Rc<[SourceFile]>>,
    /// The files below a root, and those of them whose code runs in its program.
    files_below: FxHashMap<SourceFile, Rc<FxHashSet<SourceFile>>>,
    program_files: FxHashMap<SourceFile, Rc<FxHashSet<SourceFile>>>,
    name_uses: FxHashMap<Box<str>, FxHashMap<SourceFile, bool>>,
    extend_name_uses: FxHashMap<Box<str>, FxHashMap<SourceFile, bool>>,
    roots: FxHashMap<SearchKey, Rc<[SourceFile]>>,
    extend_roots: FxHashMap<SearchKey, Rc<[SourceFile]>>,
}

impl<'w> ProgramSearch<'w> {
    pub(crate) fn new(analyzer: Analyzer<'w>) -> Self {
        Self {
            analyzer,
            importers: analyzer.importers(|_| true),
            runners: analyzer.importers(ImportKind::runs_code),
            dependents: FxHashMap::default(),
            files_below: FxHashMap::default(),
            program_files: FxHashMap::default(),
            name_uses: FxHashMap::default(),
            extend_name_uses: FxHashMap::default(),
            roots: FxHashMap::default(),
            extend_roots: FxHashMap::default(),
        }
    }

    pub(crate) fn importers(&self) -> &FxHashMap<Uri, Vec<Uri>> {
        &self.importers
    }

    pub(crate) fn dependent_uris(&self, uri: &Uri) -> Vec<Uri> {
        Analyzer::dependents_in(&self.importers, uri)
    }

    /// The analysis of `file` alone, then those of the programs it is part of. A dependent whose code runs in one of
    /// them is skipped: its own analysis would only repeat a part of that program. So is a program whose other files
    /// don't contain `name`: nothing in them can use it. `find_in_context` reads those that may know a type.
    pub(crate) fn analyses_of(
        &mut self,
        file: SourceFile,
        name: Option<&str>,
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        let roots = self.roots(file, name);

        self.analyzer.root_documents(file, &roots)
    }

    pub(crate) fn roots(&mut self, file: SourceFile, name: Option<&str>) -> Rc<[SourceFile]> {
        let key = (file, name.map(Box::from));

        if let Some(roots) = self.roots.get(&key) {
            return roots.clone();
        }

        let roots: Rc<[SourceFile]> = self.find_roots(file, name, Self::can_use_name).into();

        self.roots.insert(key, roots.clone());

        roots
    }

    /// `analyses_of`, but a candidate file is kept only when `name` occurs there right after `extends` or `new`: the
    /// positions a direct subtype names its parent in. Used by `subtypes`, where a bare-name search like `roots`
    /// widens to nearly every file once the parent's name is a common word.
    pub(crate) fn analyses_extending(
        &mut self,
        file: SourceFile,
        name: &str,
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        let roots = self.extend_roots(file, name);

        self.analyzer.root_documents(file, &roots)
    }

    fn extend_roots(&mut self, file: SourceFile, name: &str) -> Rc<[SourceFile]> {
        let key = (file, Some(Box::from(name)));

        if let Some(roots) = self.extend_roots.get(&key) {
            return roots.clone();
        }

        let roots: Rc<[SourceFile]> = self
            .find_roots(file, Some(name), Self::can_extend_name)
            .into();

        self.extend_roots.insert(key, roots.clone());

        roots
    }

    /// `roots` for the name at `offset`.
    pub(crate) fn roots_at(
        &mut self,
        file: SourceFile,
        ast: &Ast,
        offset: u32,
    ) -> Rc<[SourceFile]> {
        if self.analyzer.is_local_variable(file, ast, offset) {
            return Rc::new([file]);
        }

        self.roots(file, Analyzer::name_at(ast, offset).as_deref())
    }

    fn find_roots(
        &mut self,
        file: SourceFile,
        name: Option<&str>,
        mut matches: impl FnMut(&mut Self, SourceFile, &str) -> bool,
    ) -> Vec<SourceFile> {
        let mut program_files = (*self.program_files(file)).clone();
        let mut roots = vec![file];
        let dependents = self.dependents(file);

        let Some(name) = name else {
            for &root in &*dependents {
                if !program_files.contains(&root) {
                    program_files.extend(&*self.program_files(root));
                    roots.push(root);
                }
            }

            return roots;
        };

        let mut candidates: Vec<(SourceFile, Vec<SourceFile>)> = dependents
            .iter()
            .map(|&root| {
                let files = self.files_below(root);
                let files = files
                    .iter()
                    .copied()
                    .filter(|&file| !program_files.contains(&file) && matches(self, file, name))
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

            program_files.extend(&*self.program_files(root));
            roots.push(root);
        }
    }

    fn can_use_name(&mut self, file: SourceFile, name: &str) -> bool {
        if !self.name_uses.contains_key(name) {
            self.name_uses.insert(name.into(), FxHashMap::default());
        }

        *self
            .name_uses
            .get_mut(name)
            .expect("inserted above")
            .entry(file)
            .or_insert_with(|| self.analyzer.can_use_name(file, name))
    }

    fn can_extend_name(&mut self, file: SourceFile, name: &str) -> bool {
        if !self.extend_name_uses.contains_key(name) {
            self.extend_name_uses
                .insert(name.into(), FxHashMap::default());
        }

        *self
            .extend_name_uses
            .get_mut(name)
            .expect("inserted above")
            .entry(file)
            .or_insert_with(|| self.analyzer.can_extend_name(file, name))
    }

    /// Direct and indirect importers of `file`, those no file runs first: their programs cover most of the others.
    fn dependents(&mut self, file: SourceFile) -> Rc<[SourceFile]> {
        if let Some(dependents) = self.dependents.get(&file) {
            return dependents.clone();
        }

        let workspace = self.analyzer.workspace;
        let (roots, others): (Vec<Uri>, Vec<Uri>) =
            Analyzer::dependents_in(&self.importers, file.uri(workspace.db()))
                .into_iter()
                .partition(|dependent| !self.runners.contains_key(dependent));
        let dependents: Rc<[SourceFile]> = roots
            .iter()
            .chain(&others)
            .filter_map(|dependent| workspace.file(dependent))
            .collect();

        self.dependents.insert(file, dependents.clone());

        dependents
    }

    fn files_below(&mut self, root: SourceFile) -> Rc<FxHashSet<SourceFile>> {
        let analyzer = self.analyzer;

        self.files_below
            .entry(root)
            .or_insert_with(|| Rc::new(analyzer.collect_files_below(root, |_| true)))
            .clone()
    }

    fn program_files(&mut self, root: SourceFile) -> Rc<FxHashSet<SourceFile>> {
        let analyzer = self.analyzer;

        self.program_files
            .entry(root)
            .or_insert_with(|| Rc::new(analyzer.collect_files_below(root, ImportKind::runs_code)))
            .clone()
    }
}

impl<'w> Analyzer<'w> {
    /// The programs that `definition`, `references` and `rename` analyze first for the name at `position`.
    #[must_use]
    pub fn search_program_uris(&self, uri: &Uri, position: Position) -> Vec<Uri> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };

        ProgramSearch::new(*self)
            .roots_at(file, ast, offset)
            .iter()
            .map(|root| root.uri(self.workspace.db()).clone())
            .collect()
    }

    /// The programs that `subtypes` analyzes first for the name at `position`: those of files naming it right
    /// after `extends` or `new`, not every file using the bare name `search_program_uris` would widen to.
    #[must_use]
    pub fn search_extending_program_uris(&self, uri: &Uri, position: Position) -> Vec<Uri> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };
        let Some(name) = SourceText::new(ast.source()).name_at(offset as usize) else {
            return Vec::new();
        };

        ProgramSearch::new(*self)
            .extend_roots(file, name)
            .iter()
            .map(|root| root.uri(self.workspace.db()).clone())
            .collect()
    }

    /// The programs that `hover`, `completions`, `signature_help` and `code_actions_for` analyze.
    #[must_use]
    pub fn type_program_uris(&self, uri: &Uri) -> Vec<Uri> {
        let Some(file) = self.workspace.file(uri) else {
            return Vec::new();
        };

        self.type_roots(file)
            .into_iter()
            .map(|root| root.uri(self.workspace.db()).clone())
            .collect()
    }

    /// One program running `file`, and some others as well when `file` leaves a variable unresolved: each of them can
    /// define it with another type. As there can be hundreds, the types that only the ones left out give it are missed.
    /// A parameter without a declared type alone doesn't add the others, so it has the type that the calls of one program
    /// give it. A module of `SharedModules` is its own program: the calls of all modules give the parameter its type.
    pub(crate) fn type_roots(self, file: SourceFile) -> Vec<SourceFile> {
        if SharedProgram::module_analysis(self.workspace.db(), file)
            .is_some_and(|analysis| !Self::has_unresolved_variables(analysis, file))
        {
            return vec![file];
        }

        self.type_roots_from(file, Self::type_analysis)
    }

    fn type_roots_from(
        self,
        file: SourceFile,
        analyze: impl Fn(Self, SourceFile) -> Option<&'w Analysis>,
    ) -> Vec<SourceFile> {
        let mut entries = self.entry_files(file);
        let Some((&first, rest)) = entries.split_first() else {
            return Vec::new();
        };

        if rest.is_empty()
            || !analyze(self, file)
                .is_some_and(|analysis| Self::has_unresolved_variables(analysis, file))
        {
            vec![first]
        } else {
            entries.truncate(Self::MAX_TYPE_PROGRAMS);

            entries
        }
    }

    /// The analyses of `type_roots(file)` with all references.
    pub(crate) fn call_analyses(self, file: SourceFile) -> Vec<(&'w Analysis, DocumentIndex)> {
        let roots = self.type_roots_from(file, Self::file_analysis);

        self.analyze_files(&roots);

        self.root_documents(file, &roots)
    }

    /// `analyses_of` for the name at `offset`.
    pub(crate) fn analyses_at(
        self,
        file: SourceFile,
        ast: &Ast,
        offset: u32,
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        let roots = ProgramSearch::new(self).roots_at(file, ast, offset);

        self.analyze_files(&roots);

        self.root_documents(file, &roots)
    }

    pub(crate) fn root_documents(
        self,
        file: SourceFile,
        roots: &[SourceFile],
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        roots
            .iter()
            .filter_map(|&root| {
                let analysis = self.file_analysis(root)?;

                Some((analysis, analysis.document(file)?))
            })
            .collect()
    }

    /// Whether `offset` is at a variable of a function, which no other file can use.
    fn is_local_variable(self, file: SourceFile, ast: &Ast, offset: u32) -> bool {
        let source = SourceText::new(ast.source());

        // Both give the variables of a function away as a map.
        if [LOCALS, OUTER]
            .iter()
            .any(|name| source.find_name(name).next().is_some())
        {
            return false;
        }

        let Some(analysis) = self.file_analysis(file) else {
            return false;
        };
        let Some(document) = analysis.document(file) else {
            return false;
        };

        Context::new(ast, analysis, document, offset)
            .referenced_slots()
            .is_some_and(|(node, slots)| {
                matches!(ast.kind(node), NodeKind::Identifier(_))
                    && slots
                        .iter()
                        .all(|&slot| analysis.model().is_function_variable(slot))
            })
    }

    /// The analyses that `ProgramSearch` finds, for a request with a single search.
    pub(crate) fn analyses_of(
        self,
        file: SourceFile,
        name: Option<&str>,
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        let mut programs = ProgramSearch::new(self);

        self.analyze_files(&programs.roots(file, name));

        programs.analyses_of(file, name)
    }

    /// `analyses_of`, but through `ProgramSearch::analyses_extending`: only the programs of files naming `name`
    /// right after `extends` or `new`, for a request with a single search of `subtypes`.
    pub(crate) fn analyses_extending(
        self,
        file: SourceFile,
        name: &str,
    ) -> Vec<(&'w Analysis, DocumentIndex)> {
        let mut programs = ProgramSearch::new(self);

        self.analyze_files(&programs.extend_roots(file, name));

        programs.analyses_extending(file, name)
    }

    fn has_unresolved_variables(analysis: &Analysis, file: SourceFile) -> bool {
        analysis
            .document(file)
            .map(|document| analysis.diagnostics(document))
            .is_some_and(|diagnostics| {
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.kind == DiagnosticKind::UnresolvedReference)
            })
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
        self.name_occurs(file, name, |_, _| true)
    }

    /// Whether `name` occurs in `file` right after `extends` or `new`, other than in the text of a comment or as a
    /// part of a string: the only positions a direct subtype names its parent in its own text, whether in a
    /// `@extends` comment, a `type ... extends` statement, or a `new Parent` instance.
    pub(crate) fn can_extend_name(self, file: SourceFile, name: &str) -> bool {
        self.name_occurs(file, name, Self::preceded_by_extends_or_new)
    }

    fn name_occurs(
        self,
        file: SourceFile,
        name: &str,
        place_matches: impl Fn(&str, usize) -> bool,
    ) -> bool {
        let db = self.workspace.db();
        let Some(text) = file.text(db) else {
            return false;
        };
        let source = SourceText::new(text);
        let written_name = name.replace('"', "\"\"");
        let mut places = source
            .find_name(&written_name)
            .filter(|&place| place_matches(text, place))
            .peekable();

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

    /// Whether the word right before `place` (skipping whitespace) is `extends` or `new`.
    fn preceded_by_extends_or_new(text: &str, place: usize) -> bool {
        let before = text[..place].trim_end();
        let start = before
            .char_indices()
            .rev()
            .take_while(|&(_, c)| c.is_alphanumeric() || c == '_')
            .last()
            .map_or(before.len(), |(at, _)| at);

        matches!(&before[start..], "extends" | "new")
    }

    /// Puts the roots of the smallest programs first: the test of a module before the programs that use everything.
    pub fn sort_by_size(&self, roots: &mut [(Uri, RootKind)]) {
        roots.sort_by_cached_key(|(root, _)| {
            let size = self.workspace.file(root).map_or(0, |root| {
                self.collect_files_below(root, ImportKind::runs_code).len()
            });

            (size, root.clone())
        });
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
