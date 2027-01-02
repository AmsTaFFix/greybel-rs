use std::cmp::Reverse;
use std::rc::Rc;

use greybel_core::syntax::{Assignment, Call};
use greybel_core::{Ast, NodeId, NodeKind};
use greybel_documents::{ImportKind, SourceFile, Uri};
use indexmap::IndexSet;
use rustc_hash::{FxBuildHasher, FxHashMap, FxHashSet};

use super::Analyzer;
use super::file_names::{FileNames, TypeSources};
use crate::analysis::Analysis;
use crate::diagnostic::DiagnosticKind;
use crate::member_access::MemberAccess;
use crate::model::{DocumentIndex, Site};
use crate::types::{Type, TypeId};

/// What a request has to know the type of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TypedPlace {
    /// The map whose member is at the offset.
    Receiver,
    /// The expression at the offset.
    Value,
}

/// Finds programs that may know a type, and keeps what it has read of the files for the next place.
pub(crate) struct ContextSearch<'w> {
    analyzer: Analyzer<'w>,
    /// Files that are not worth a program of their own.
    known_files: FxHashSet<SourceFile>,
    importers: FxHashMap<Uri, Vec<Uri>>,
    program_importers: FxHashMap<Uri, Vec<Uri>>,
    files_below: FxHashMap<SourceFile, Rc<FxHashSet<SourceFile>>>,
    /// Whether a file assigns or calls a name, or `None` if it does not use it.
    name_uses: FxHashMap<(SourceFile, String), Option<bool>>,
    file_names: FxHashMap<SourceFile, FileNames<'w>>,
}

impl<'w> Analyzer<'w> {
    /// Each program costs an analysis of its own, and none may know the type.
    pub(crate) const MAX_CONTEXT_PROGRAMS: usize = 16;

    /// The first result of `find` in the programs of a `ContextSearch`.
    pub(crate) fn find_in_context<T>(
        self,
        file: SourceFile,
        offset: u32,
        place: TypedPlace,
        mut find: impl FnMut(&'w Analysis, DocumentIndex) -> Option<T>,
    ) -> Option<T> {
        ContextSearch::new(self, FxHashSet::default())
            .find_roots(self.file_analysis(file)?, file, offset, place)
            .into_iter()
            .take(Self::MAX_CONTEXT_PROGRAMS)
            .find_map(|root| {
                let analysis = self.file_analysis(root)?;

                find(analysis, analysis.document(file)?)
            })
    }

    /// The names that the type at `offset` depends on, or none if it is known.
    fn find_context_names(
        self,
        analysis: &Analysis,
        file: SourceFile,
        offset: u32,
        place: TypedPlace,
    ) -> FxHashSet<String> {
        let mut names = FxHashSet::default();
        let (Some(ast), Some(document)) = (
            file.parse(self.workspace.db()).ast(),
            analysis.document(file),
        ) else {
            return names;
        };
        let path = ast.path_at(offset);
        let value = match place {
            TypedPlace::Receiver => path.iter().rev().find_map(|&node| {
                let access = MemberAccess::from_node(ast, node)?;
                let key = ast.span(access.key);

                (key.start <= offset && offset <= key.end).then_some(access.base)
            }),
            TypedPlace::Value => path.last().map(|&node| {
                // The type of `service` in `app.service` is that of the whole expression.
                let member = path.iter().rev().nth(1).copied().filter(|&parent| {
                    matches!(ast.kind(parent), NodeKind::Member(member) if member.identifier == node)
                });

                member.unwrap_or(node)
            }),
        };
        let Some(value) = value.filter(|&value| Self::is_type_open(analysis, document, value))
        else {
            return names;
        };

        if let Some(variable) = Self::collect_chain_names(ast, value, &mut names) {
            let range = Self::range(ast, ast.span(variable));
            let is_unresolved = analysis.diagnostics(document).iter().any(|diagnostic| {
                diagnostic.kind == DiagnosticKind::UnresolvedReference && diagnostic.range == range
            });

            if let Some(name) = ast.name(variable).filter(|_| is_unresolved) {
                return FxHashSet::from_iter([name.to_owned()]);
            }
        }

        names.extend(Self::find_open_functions(ast, analysis, document, &path));
        names.extend(
            analysis
                .diagnostics(document)
                .iter()
                .filter(|diagnostic| {
                    matches!(
                        diagnostic.kind,
                        DiagnosticKind::UnresolvedReference | DiagnosticKind::InvalidAnnotation
                    )
                })
                .filter_map(|diagnostic| Self::text_in(ast, diagnostic.range))
                .filter(|text| text.chars().all(|c| c.is_alphanumeric() || c == '_'))
                .map(str::to_owned),
        );

        names
    }

    /// Whether another program can know more about the type of `node` than `analysis`.
    fn is_type_open(analysis: &Analysis, document: DocumentIndex, node: NodeId) -> bool {
        let types = analysis.types();

        analysis.node_type(document, node).is_none_or(|ty| {
            types.variants(ty).all(|variant| {
                variant == TypeId::NULL
                    || matches!(
                        types.get(variant),
                        Type::Unknown | Type::Any | Type::Never | Type::TypeParameter { .. }
                    )
            })
        })
    }

    /// Adds the members that `node` reads, as `log` in `app.log`, and returns the variable that it starts from.
    fn collect_chain_names(
        ast: &Ast,
        mut node: NodeId,
        names: &mut FxHashSet<String>,
    ) -> Option<NodeId> {
        loop {
            node = match ast.kind(node) {
                NodeKind::Identifier(_) => return Some(node),
                NodeKind::Parenthesis(parenthesis) => parenthesis.expression,
                NodeKind::Call(call) => call.base,
                NodeKind::Member(_) | NodeKind::Index(_) => {
                    let access = MemberAccess::from_node(ast, node)?;

                    names.extend(access.name_text(ast).map(String::from));

                    access.base
                }
                _ => return None,
            };
        }
    }

    /// The names of the functions in `path` with a parameter that has no annotation: their calls give it a type.
    fn find_open_functions(
        ast: &Ast,
        analysis: &Analysis,
        document: DocumentIndex,
        path: &[NodeId],
    ) -> Vec<String> {
        let model = analysis.model();

        path.iter()
            .filter_map(|&node| {
                let NodeKind::Function(function) = ast.kind(node) else {
                    return None;
                };
                let data = model.function(model.function_at(Site { document, node })?);
                let is_open = data.parameters.iter().any(|parameter| {
                    data.doc
                        .as_ref()
                        .and_then(|doc| doc.param(&parameter.name))
                        .is_none_or(|param| param.ty.is_none())
                });

                if !is_open {
                    return None;
                }

                let NodeKind::Assignment(assignment) = ast.kind(function.assignment?) else {
                    return None;
                };

                match MemberAccess::from_node(ast, assignment.variable) {
                    Some(access) => access.name_text(ast).map(String::from),
                    None => ast.name(assignment.variable).map(str::to_owned),
                }
            })
            .collect()
    }
}

impl<'w> ContextSearch<'w> {
    pub(crate) fn new(analyzer: Analyzer<'w>, known_files: FxHashSet<SourceFile>) -> Self {
        Self {
            analyzer,
            known_files,
            importers: analyzer.importers(ImportKind::is_dependency),
            program_importers: analyzer.importers(ImportKind::runs_code),
            files_below: FxHashMap::default(),
            name_uses: FxHashMap::default(),
            file_names: FxHashMap::default(),
        }
    }

    /// The programs of `files` that are not searched yet.
    pub(crate) fn find_other_roots(
        &self,
        files: &[SourceFile],
        searched_roots: &IndexSet<SourceFile, FxBuildHasher>,
    ) -> Vec<SourceFile> {
        self.find_dependents(files)
            .into_iter()
            .filter(|root| !searched_roots.contains(root))
            .collect()
    }

    /// Those of `other_roots` in which a value of the searched type can reach a receiver through a file that is not
    /// known yet. At most `MAX_CONTEXT_PROGRAMS`.
    pub(crate) fn find_source_roots(
        &mut self,
        other_roots: Vec<SourceFile>,
        sources: &[TypeSources],
    ) -> Vec<SourceFile> {
        let db = self.analyzer.workspace.db();
        let mut program_files: FxHashSet<SourceFile> = FxHashSet::default();
        let mut roots = Vec::new();

        for root in other_roots {
            if program_files.contains(&root) {
                continue;
            }

            let files: Vec<SourceFile> = self
                .files_below(root)
                .difference(&self.known_files)
                .copied()
                .collect();

            for &file in &files {
                self.file_names.entry(file).or_insert_with(|| {
                    file.parse(db)
                        .ast()
                        .map(|ast| FileNames::new(ast))
                        .unwrap_or_default()
                });
            }

            let names: Vec<&FileNames<'_>> = files
                .iter()
                .filter_map(|file| self.file_names.get(file))
                .collect();

            if sources
                .iter()
                .any(|sources| FileNames::can_reach(&names, sources))
            {
                program_files.extend(self.analyzer.collect_program_files(root));
                roots.push(root);
            }

            if roots.len() == Analyzer::MAX_CONTEXT_PROGRAMS {
                break;
            }
        }

        roots
    }

    /// Programs that may know the type at `offset` of `file` if `analysis` doesn't, such as those that define the
    /// variable it comes from or call the function around it. They need not contain the name that is searched.
    pub(crate) fn find_roots(
        &mut self,
        analysis: &Analysis,
        file: SourceFile,
        offset: u32,
        place: TypedPlace,
    ) -> Vec<SourceFile> {
        let dependents = self.find_dependents(&[file]);

        if dependents.is_empty() {
            return Vec::new();
        }

        let names = self
            .analyzer
            .find_context_names(analysis, file, offset, place);

        if names.is_empty() {
            return Vec::new();
        }

        let own_files = self.files_below(file);
        let mut candidates: Vec<(SourceFile, bool, usize)> = Vec::new();

        for root in dependents {
            let files = self.files_below(root);
            let uses: Vec<bool> = names
                .iter()
                .filter_map(|name| {
                    files
                        .difference(&own_files)
                        .filter_map(|&file| self.name_use(file, name))
                        .reduce(|a, b| a || b)
                })
                .collect();

            if !uses.is_empty() {
                candidates.push((root, uses.contains(&true), uses.len()));
            }
        }

        candidates.sort_by_key(|&(_, has_source, count)| (!has_source, Reverse(count)));

        let mut program_files: FxHashSet<SourceFile> = FxHashSet::default();
        let mut roots = Vec::new();

        for (root, ..) in candidates {
            if !program_files.contains(&root) {
                program_files.extend(self.analyzer.collect_program_files(root));
                roots.push(root);
            }
        }

        roots
    }

    pub(crate) fn files_below(&mut self, root: SourceFile) -> Rc<FxHashSet<SourceFile>> {
        let analyzer = self.analyzer;

        Rc::clone(self.files_below.entry(root).or_insert_with(|| {
            Rc::new(analyzer.collect_files_below(root, ImportKind::is_dependency))
        }))
    }

    /// Direct and indirect importers of `files` except known ones, those no file runs first.
    fn find_dependents(&self, files: &[SourceFile]) -> Vec<SourceFile> {
        let workspace = self.analyzer.workspace;
        let mut uris: Vec<&Uri> = files.iter().map(|file| file.uri(workspace.db())).collect();
        let mut visited_uris: FxHashSet<&Uri> = uris.iter().copied().collect();
        let mut next = 0;

        while let Some(&uri) = uris.get(next) {
            next += 1;

            for importer in self.importers.get(uri).into_iter().flatten() {
                if visited_uris.insert(importer) {
                    uris.push(importer);
                }
            }
        }

        let (roots, others): (Vec<&Uri>, Vec<&Uri>) = uris
            .into_iter()
            .skip(files.len())
            .partition(|uri| !self.program_importers.contains_key(*uri));

        roots
            .into_iter()
            .chain(others)
            .filter_map(|uri| workspace.file(uri))
            .filter(|file| !self.known_files.contains(file))
            .collect()
    }

    fn name_use(&mut self, file: SourceFile, name: &str) -> Option<bool> {
        let key = (file, name.to_owned());

        if let Some(&name_use) = self.name_uses.get(&key) {
            return name_use;
        }

        let name_use = self.analyzer.can_use_name(file, name).then(|| {
            file.parse(self.analyzer.workspace.db())
                .ast()
                .is_some_and(|ast| {
                    ast.nodes().iter().any(|(_, node)| match &node.kind {
                        NodeKind::Assignment(Assignment {
                            variable: target, ..
                        })
                        | NodeKind::Call(Call { base: target, .. }) => {
                            ast.name(*target) == Some(name)
                        }
                        _ => false,
                    })
                })
        });

        self.name_uses.insert(key, name_use);

        name_use
    }
}
