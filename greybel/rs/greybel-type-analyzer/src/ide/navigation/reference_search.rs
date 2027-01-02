use std::rc::Rc;

use greybel_core::{Ast, NodeId, NodeKind};
use greybel_documents::{SourceFile, Uri};
use rustc_hash::{FxHashMap, FxHashSet};

use super::group::SlotLink;
use super::{ImportFlow, LinkScope, LinkTable, Location, ReferenceSet};
use crate::analysis::Analysis;
use crate::analyzer::{Analyzer, ContextSearch, ProgramSearch, TypedPlace};
use crate::ide::Context;
use crate::member_access::MemberAccess;
use crate::model::{DocumentIndex, Site, SlotId, TypeNameId};
use crate::types::{FunctionRef, Type, TypeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start<'w> {
    Offset(u32),
    /// The definition of the member `name`, or of a variable without one. An offset doesn't identify it: generated
    /// identifiers have empty spans, which `path_at` skips. `map[key] = value` defines a member per value of `key`.
    Definition {
        node: NodeId,
        name: Option<&'w str>,
    },
}

type PossibleSearch<'w> = (*const Analysis, Vec<&'w str>, bool);

pub(crate) struct ReferenceSearch<'w> {
    analyzer: Analyzer<'w>,
    programs: ProgramSearch<'w>,
    links: LinkTable<'w>,
    flow: ImportFlow,
    scope: LinkScope,
    set: ReferenceSet,
    starts: Vec<(SourceFile, Start<'w>)>,
    analyses: Vec<(&'w Analysis, FxHashSet<SlotId>)>,
    own_definitions: Vec<Location>,
    /// The declarations of types named like the searched variable, with the offset of the name.
    type_declarations: FxHashSet<(SourceFile, u32, &'w str)>,
    /// The types whose uses are found, by analysis.
    type_searches: FxHashSet<(*const Analysis, TypeNameId)>,
    member_names: FxHashSet<&'w str>,
    /// The names searched for possible uses, by analysis.
    possible_searches: FxHashSet<PossibleSearch<'w>>,
    is_member_method: bool,
}

impl<'w> ReferenceSearch<'w> {
    pub(crate) fn new(analyzer: Analyzer<'w>, flow: ImportFlow, scope: LinkScope) -> Self {
        Self {
            analyzer,
            programs: ProgramSearch::new(analyzer),
            links: LinkTable::new(analyzer),
            flow,
            scope,
            set: ReferenceSet::default(),
            starts: Vec::new(),
            analyses: Vec::new(),
            own_definitions: Vec::new(),
            type_declarations: FxHashSet::default(),
            type_searches: FxHashSet::default(),
            member_names: FxHashSet::default(),
            possible_searches: FxHashSet::default(),
            is_member_method: true,
        }
    }

    /// The references with the slots that they refer to in each analysis.
    pub(crate) fn run(
        mut self,
        file: SourceFile,
        offset: u32,
    ) -> (ReferenceSet, Vec<(&'w Analysis, FxHashSet<SlotId>)>) {
        let mut extra_roots: Vec<SourceFile> = Vec::new();
        let mut next = 0;
        let mut analyzed_count = 0;

        let mut has_context_roots = self.scope == LinkScope::Own;

        self.starts.push((file, Start::Offset(offset)));

        loop {
            while let Some(&(file, start)) = self.starts.get(next) {
                if next == analyzed_count {
                    self.analyze_programs_of_starts(next);
                    analyzed_count = self.starts.len();
                }

                next += 1;

                let roots = self.start_roots(file, start);

                for (analysis, document) in self.analyzer.root_documents(file, &roots) {
                    self.visit(analysis, document, start);
                }

                for &root in &extra_roots {
                    self.visit_root(root, file, start);
                }

                if next == 1 && self.analyses.is_empty() {
                    self.visit_context(file, offset);
                }
            }

            let mut roots: Vec<SourceFile> = self
                .find_uncertain_roots()
                .into_iter()
                .filter(|root| !extra_roots.contains(root))
                .collect();

            if roots.is_empty() && !has_context_roots {
                has_context_roots = true;
                roots = self.find_context_roots();
            }

            if roots.is_empty() {
                break;
            }

            self.analyzer.analyze_files(&roots);

            for &root in &roots {
                for (file, start) in self.starts.clone() {
                    self.visit_root(root, file, start);
                }
            }

            extra_roots.extend(roots);
        }

        self.add_uses_of_types();
        self.add_unreachable_uses();
        self.set.finish(&self.own_definitions);

        (self.set, self.analyses)
    }

    /// Analyzes what the searches from `first` on need, all at the same time.
    fn analyze_programs_of_starts(&mut self, first: usize) {
        let mut roots: Vec<SourceFile> = Vec::new();
        let mut known_roots: FxHashSet<SourceFile> = FxHashSet::default();

        let starts = self.starts[first..].to_vec();

        for (file, start) in starts {
            roots.extend(
                self.start_roots(file, start)
                    .iter()
                    .filter(|&&root| known_roots.insert(root)),
            );
        }

        self.analyzer.analyze_files(&roots);
    }

    fn start_roots(&mut self, file: SourceFile, start: Start<'w>) -> Rc<[SourceFile]> {
        let Some(ast) = file.parse(self.analyzer.workspace().db()).ast() else {
            return self.programs.roots(file, None);
        };
        let offset = match start {
            Start::Offset(offset) => offset,
            Start::Definition {
                name: Some(name), ..
            } => return self.programs.roots(file, Some(name)),
            Start::Definition { node, .. } if ast.span(node).is_empty() => {
                return self.programs.roots(file, None);
            }
            Start::Definition { node, .. } => MemberAccess::name_span(ast, node).start,
        };

        self.programs.roots_at(file, ast, offset)
    }

    fn visit_context(&mut self, file: SourceFile, offset: u32) {
        let analyzer = self.analyzer;
        let _ =
            analyzer.find_in_context(file, offset, TypedPlace::Receiver, |analysis, document| {
                self.visit(analysis, document, Start::Offset(offset));

                (!self.analyses.is_empty()).then_some(())
            });
    }

    /// A program for each possible use whose receiver the analyzed programs don't know, analyzed at the same time.
    fn find_context_roots(&self) -> Vec<SourceFile> {
        if self.set.possible_references.is_empty() {
            return Vec::new();
        }

        let db = self.analyzer.workspace().db();
        let mut analyses: FxHashMap<SourceFile, &Analysis> = FxHashMap::default();

        for (analysis, _) in &self.analyses {
            for &file in analysis.documents() {
                analyses.entry(file).or_insert(analysis);
            }
        }

        let mut search = ContextSearch::new(self.analyzer, analyses.keys().copied().collect());
        let mut roots: Vec<SourceFile> = Vec::new();
        // Each program that has a use lists it.
        let mut visited_sites = self.set.sites.clone();

        for ((file, node), _) in &self.set.possible_references {
            if !visited_sites.insert((*file, *node)) {
                continue;
            }

            let (Some(analysis), Some(ast)) = (analyses.get(file), file.parse(db).ast()) else {
                continue;
            };
            let offset = ast.span(*node).start;
            let root = search
                .find_roots(analysis, *file, offset, TypedPlace::Receiver)
                .into_iter()
                .find(|&root| {
                    let files = search.files_below(root);

                    self.starts.iter().any(|(file, _)| files.contains(file))
                });

            if let Some(root) = root.filter(|root| !roots.contains(root)) {
                roots.push(root);
            }

            if roots.len() == Analyzer::MAX_CONTEXT_PROGRAMS {
                break;
            }
        }

        roots
    }

    fn visit_root(&mut self, root: SourceFile, file: SourceFile, start: Start<'w>) {
        if let Some(analysis) = self.analyzer.file_analysis(root)
            && let Some(document) = analysis.document(file)
        {
            self.visit(analysis, document, start);
        }
    }

    fn visit(&mut self, analysis: &'w Analysis, document: DocumentIndex, start: Start<'w>) {
        let analyzer = self.analyzer;
        let Some(ast) = self.ast(analysis, document) else {
            return;
        };
        let position = self
            .analyses
            .iter()
            .position(|(candidate, _)| std::ptr::eq(*candidate, analysis));
        let is_known = |slots: &[SlotId]| {
            position.is_some_and(|position| {
                let (_, known_slots) = &self.analyses[position];

                slots.iter().all(|slot| known_slots.contains(slot))
            })
        };
        let (slots, start_site) = match start {
            Start::Offset(offset) => {
                let site = Context::new(ast, analysis, document, offset)
                    .referenced_slots()
                    .map(|(node, _)| Site { document, node });
                let mut slots = analyzer
                    .start_slots(analysis, document, ast, offset)
                    .unwrap_or_default();

                if let Some(site) = site {
                    let names = Analyzer::entry_names(analysis, &slots);

                    slots.retain(|slot| !Self::is_computed_key(ast, site.node, names.get(slot)));
                }

                (slots, site)
            }
            Start::Definition { node, name } => {
                let site = Site { document, node };
                let slots = analysis.references().slots(site);

                if is_known(slots) {
                    return;
                }

                let names = Analyzer::entry_names(analysis, slots);
                let slots = slots
                    .iter()
                    .copied()
                    .filter(|slot| names.get(slot).copied() == name)
                    .collect();

                (slots, Some(site))
            }
        };

        if slots.is_empty() || is_known(&slots) {
            return;
        }

        let members = analysis.model().member_entries();
        let group = match self.scope {
            LinkScope::Group => analyzer.group_slots(analysis, &members, &slots, start_site),
            LinkScope::Own => slots.iter().map(|&slot| (slot, SlotLink::Start)).collect(),
        };

        if self.analyses.is_empty() {
            let references = analysis.references();
            let sites = group
                .iter()
                .filter(|&&(_, link)| link == SlotLink::Start)
                .flat_map(|&(slot, _)| references.definition_sites(slot).iter().copied())
                .collect();

            self.own_definitions = analyzer.locations(analysis, sites);
        }

        self.set
            .group
            .extend(analyzer.collect_group_members(analysis, &members, &group));

        if self.scope == LinkScope::Group {
            self.set
                .builtin_uses
                .extend(analyzer.find_builtin_uses(analysis, &members, &group));
        }

        let slots = group.into_iter().map(|(slot, _)| slot).collect();
        let slots = self.links.link_slots(analysis, slots, self.flow);

        self.add_uses(analysis, &slots);

        match position {
            Some(position) => self.analyses[position].1.extend(slots),
            None => self.analyses.push((analysis, slots.into_iter().collect())),
        }
    }

    fn add_uses(&mut self, analysis: &'w Analysis, slots: &[SlotId]) {
        let analyzer = self.analyzer;
        let references = analysis.references();
        let entry_names = Analyzer::entry_names(analysis, slots);
        let is_computed_key = |site: &Site| {
            self.ast(analysis, site.document).is_some_and(|ast| {
                references
                    .slots(*site)
                    .iter()
                    .filter(|slot| slots.contains(slot))
                    .all(|slot| Self::is_computed_key(ast, site.node, entry_names.get(slot)))
            })
        };
        let (computed_keys, sites): (Vec<Site>, Vec<Site>) = references
            .find_reference_sites(slots)
            .filter(|&site| !analyzer.is_synthetic(analysis, site))
            .partition(is_computed_key);

        self.set
            .computed_keys
            .extend(analyzer.locations(analysis, computed_keys));

        self.set.sites.extend(sites.iter().filter_map(|site| {
            Some((
                *analysis.documents().get(site.document as usize)?,
                site.node,
            ))
        }));
        self.set
            .locations
            .extend(analyzer.locations(analysis, sites));

        for id in analyzer.named_types(analysis, slots) {
            let declaration = analysis.model().type_scope().get(id);

            self.add_type_names(analysis, id);

            if let Some(&file) = analysis.documents().get(declaration.document as usize) {
                self.type_declarations
                    .insert((file, declaration.span.start, &declaration.name));
            }
        }

        for (file, span, location) in analyzer.member_declaration_locations(analysis, slots) {
            let start = (file, Start::Offset(span.start));

            self.set.locations.push(location);

            if !self.starts.contains(&start) {
                self.starts.push(start);
            }
        }

        let (names, is_method) = Analyzer::member_names(analysis, slots);

        let mut searched_names: Vec<&str> = names.iter().copied().collect();

        searched_names.sort_unstable();

        if self
            .possible_searches
            .insert((std::ptr::from_ref(analysis), searched_names, is_method))
        {
            self.set
                .possible_references
                .extend(analyzer.possible_sites(analysis, &names, is_method));
        }

        self.set
            .passed_names
            .extend(analyzer.passed_name_sites(analysis, slots, &names));
        self.member_names.extend(names);
        self.is_member_method &= is_method;

        let definitions = slots.iter().flat_map(|slot| {
            let name = entry_names.get(slot).copied();

            references
                .definition_sites(*slot)
                .iter()
                .map(move |&site| (site, name))
        });

        for (site, name) in definitions {
            let Some(&file) = analysis.documents().get(site.document as usize) else {
                continue;
            };
            let node = site.node;
            let start = (file, Start::Definition { node, name });

            if !self.starts.contains(&start) {
                self.starts.push(start);
            }
        }
    }

    fn add_type_names(&mut self, analysis: &'w Analysis, id: TypeNameId) {
        if self.type_searches.insert((analysis, id)) {
            self.set
                .locations
                .extend(self.analyzer.type_name_locations(analysis, id));
        }
    }

    /// Programs that read a file only for its types have no slots of its variables, but they name its types.
    fn add_uses_of_types(&mut self) {
        for (file, start, name) in std::mem::take(&mut self.type_declarations) {
            let roots = self.programs.roots(file, Some(name));

            self.analyzer.analyze_files(&roots);

            for (analysis, document) in self.analyzer.root_documents(file, &roots) {
                let declaration = analysis
                    .model()
                    .type_scope()
                    .iter()
                    .find(|(_, declaration)| {
                        declaration.document == document && declaration.span.start == start
                    });

                if let Some((id, _)) = declaration {
                    self.add_type_names(analysis, id);
                }
            }
        }
    }

    fn add_unreachable_uses(&mut self) {
        let known_files: FxHashSet<SourceFile> = self
            .analyses
            .iter()
            .flat_map(|(analysis, _)| analysis.documents().iter().copied())
            .collect();

        for analysis in self.analyzer.unreachable_analyses(
            self.programs.importers(),
            &known_files,
            &self.member_names,
        ) {
            self.set
                .possible_references
                .extend(self.analyzer.possible_sites(
                    analysis,
                    &self.member_names,
                    self.is_member_method,
                ));
        }
    }

    /// Roots whose programs may resolve a member that the analyzed programs don't: `analyses_of` skips a file that
    /// runs in a larger program, where its receivers can have other types than in its own.
    fn find_uncertain_roots(&self) -> Vec<SourceFile> {
        let files = self.find_uncertain_files();

        if files.is_empty() {
            return Vec::new();
        }

        let db = self.analyzer.workspace().db();
        let start_files: FxHashSet<SourceFile> =
            self.starts.iter().map(|&(file, _)| file).collect();
        let dependents: FxHashSet<Uri> = start_files
            .iter()
            .flat_map(|file| self.programs.dependent_uris(file.uri(db)))
            .collect();
        let mut roots: Vec<SourceFile> = files
            .into_iter()
            .filter_map(|file| {
                let root = Self::find_nearest_dependent(
                    file.uri(db),
                    self.programs.importers(),
                    &dependents,
                )?;

                self.analyzer.workspace().file(&root)
            })
            .filter(|&root| {
                !self
                    .analyses
                    .iter()
                    .any(|(analysis, _)| analysis.documents().first() == Some(&root))
            })
            .collect();

        roots.sort_by(|a, b| a.uri(db).cmp(b.uri(db)));
        roots.dedup();

        roots
    }

    fn find_nearest_dependent(
        file: &Uri,
        importers: &FxHashMap<Uri, Vec<Uri>>,
        dependents: &FxHashSet<Uri>,
    ) -> Option<Uri> {
        let mut uris = vec![file];
        let mut next = 0;

        while let Some(&uri) = uris.get(next) {
            next += 1;

            if dependents.contains(uri) {
                return Some(uri.clone());
            }

            for importer in importers.get(uri).into_iter().flatten() {
                if !uris.contains(&importer) {
                    uris.push(importer);
                }
            }
        }

        None
    }

    /// Files that read a variable or a member after the program has replaced its value, if the searched members can be
    /// reached from the earlier value: the file's own program may still have it there.
    fn find_uncertain_files(&self) -> FxHashSet<SourceFile> {
        let mut files = FxHashSet::default();

        for (analysis, slots) in &self.analyses {
            if !self.has_disjoint_member_slots(analysis, slots) {
                continue;
            }

            let (references, types) = (analysis.references(), analysis.types());
            let mut path_cache: FxHashMap<TypeId, bool> = FxHashMap::default();

            for (document, file, ast) in self.document_asts(analysis) {
                if files.contains(&file) {
                    continue;
                }

                let is_uncertain = ast.nodes().iter().any(|(id, node)| {
                    let identifier = match &node.kind {
                        NodeKind::Identifier(_) => id,
                        NodeKind::Member(member) => member.identifier,
                        _ => return false,
                    };
                    let Some(current) = analysis.node_type(document, id) else {
                        return false;
                    };
                    let site = Site {
                        document,
                        node: identifier,
                    };

                    references
                        .slots(site)
                        .iter()
                        .filter(|&&slot| references.definition_sites(slot).len() > 1)
                        .flat_map(|&slot| types.variants(analysis.model().slot_type(slot)))
                        .filter(|&variant| types.variants(current).all(|ty| ty != variant))
                        .any(|variant| {
                            *path_cache
                                .entry(variant)
                                .or_insert_with(|| Self::has_member_path(analysis, variant, slots))
                        })
                });

                if is_uncertain {
                    files.insert(file);
                }
            }
        }

        files
    }

    /// Whether a member in `slots` can be reached from a value of type `ty` through items, members and calls.
    fn has_member_path(analysis: &Analysis, ty: TypeId, slots: &FxHashSet<SlotId>) -> bool {
        let (model, types) = (analysis.model(), analysis.types());
        let mut stack = vec![ty];
        let mut visited_types: FxHashSet<TypeId> = FxHashSet::default();

        while let Some(ty) = stack.pop() {
            if !visited_types.insert(ty) {
                continue;
            }

            match types.get(ty) {
                Type::List(item) => stack.push(*item),
                Type::Map { key, value } => stack.extend([*key, *value]),
                Type::Union(variants) => stack.extend(variants),
                Type::Function(FunctionRef::Body(id)) => {
                    stack.push(model.slot_type(model.function(*id).return_slot));
                }
                Type::Function(FunctionRef::Signature(id)) => {
                    stack.push(model.declared_function(*id).return_type);
                }
                Type::Object(map) => {
                    let data = model.map(*map);

                    if data.entries.values().any(|slot| slots.contains(slot)) {
                        return true;
                    }

                    stack.extend(
                        data.entries
                            .values()
                            .chain([&data.isa, &data.dynamic_key, &data.dynamic_value])
                            .map(|&slot| model.slot_type(slot)),
                    );
                }
                _ => {}
            }
        }

        false
    }

    fn has_disjoint_member_slots(&self, analysis: &'w Analysis, slots: &FxHashSet<SlotId>) -> bool {
        self.document_asts(analysis).any(|(document, _, ast)| {
            ast.nodes().iter().any(|(_, node)| {
                let NodeKind::Member(member) = &node.kind else {
                    return false;
                };
                let site = Site {
                    document,
                    node: member.identifier,
                };

                ast.text(member.identifier)
                    .is_some_and(|name| self.member_names.contains(name))
                    && !analysis
                        .references()
                        .slots(site)
                        .iter()
                        .any(|slot| slots.contains(slot))
            })
        })
    }

    /// Whether `node` is the key expression of `map[key]` with the value `name`, not `map.name` or `map["name"]`.
    fn is_computed_key(ast: &Ast, node: NodeId, name: Option<&&str>) -> bool {
        name.is_some_and(|&name| {
            !matches!(ast.kind(node), NodeKind::Literal(_) | NodeKind::Member(_))
                && ast.name(node) != Some(name)
        })
    }

    fn document_asts(
        &self,
        analysis: &'w Analysis,
    ) -> impl Iterator<Item = (DocumentIndex, SourceFile, &'w Ast)> {
        analysis
            .documents()
            .iter()
            .enumerate()
            .filter_map(|(index, &file)| {
                let document = DocumentIndex::try_from(index).ok()?;

                Some((document, file, self.ast(analysis, document)?))
            })
    }

    fn ast(&self, analysis: &Analysis, document: DocumentIndex) -> Option<&'w Ast> {
        let file = *analysis.documents().get(document as usize)?;

        file.parse(self.analyzer.workspace().db())
            .ast()
            .map(|ast| &**ast)
    }
}
