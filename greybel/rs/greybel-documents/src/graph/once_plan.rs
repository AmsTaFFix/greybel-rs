use std::hash::Hash;

use greybel_core::{Ast, NodeId};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::import::ImportKind;

pub trait ProgramGraph {
    type Id: Copy + Eq + Hash;

    fn entry(&self) -> Self::Id;

    fn ast(&self, file: Self::Id) -> &Ast;

    fn directives(&self, file: Self::Id) -> Vec<(NodeId, ImportKind, Self::Id)>;

    /// In source order.
    fn code_directives(&self, file: Self::Id) -> Vec<(NodeId, ImportKind, Self::Id)> {
        let ast = self.ast(file);
        let mut directives: Vec<_> = self
            .directives(file)
            .into_iter()
            .filter(|(_, kind, _)| kind.runs_code())
            .collect();

        directives.sort_by_key(|&(node, ..)| ast.span(node).start);

        directives
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DirectiveSite<Id> {
    pub file: Id,
    pub node: NodeId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnceSite<Id> {
    /// A single-use `#include_once`, equivalent to `#include` at this site.
    Include,
    /// Files for this directive, dependencies first. A main-program site runs any files that have not run; other
    /// contexts run after them.
    Run(Vec<Id>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnceConflict<Id> {
    MixedLoad {
        target: Id,
        sites: Vec<DirectiveSite<Id>>,
    },
    IncludeOnceInBlock {
        target: Id,
        sites: Vec<DirectiveSite<Id>>,
        block_sites: Vec<DirectiveSite<Id>>,
    },
}

impl<Id: Copy> OnceConflict<Id> {
    #[must_use]
    pub fn sites(&self) -> &[DirectiveSite<Id>] {
        match self {
            Self::MixedLoad { sites, .. } | Self::IncludeOnceInBlock { sites, .. } => sites,
        }
    }

    pub fn message(
        &self,
        label: impl Fn(Id) -> String,
        location: impl Fn(DirectiveSite<Id>) -> String,
    ) -> String {
        let join = |sites: &[DirectiveSite<Id>]| {
            sites
                .iter()
                .map(|&site| location(site))
                .collect::<Vec<_>>()
                .join(", ")
        };

        match self {
            Self::MixedLoad { target, sites } => format!(
                "\"{}\" is loaded with both import_code and #include_once ({}); load it with one of them.",
                label(*target),
                join(sites)
            ),
            Self::IncludeOnceInBlock {
                target,
                sites,
                block_sites,
            } => format!(
                "\"{}\" is loaded with #include_once more than once ({}), so each #include_once of it must be at the \
                 top level of its file, not in a function or block: {}.",
                label(*target),
                join(sites),
                join(block_sites)
            ),
        }
    }
}

/// - A file loaded from a module (`#import`, at any depth) runs at program start, before the entry's first statement.
/// - A file loaded in the main program runs at its first site, as Grey Hack inserts `import_code` where it stands.
/// - A file loaded by a file that runs once runs before it, at the same place.
/// - A file loaded with `#include_once` at a single site runs there like `#include`.
#[derive(Debug, Clone)]
pub struct OncePlan<Id> {
    prelude: Vec<Id>,
    sites: FxHashMap<DirectiveSite<Id>, OnceSite<Id>>,
    inline_files: FxHashSet<Id>,
    conflicts: Vec<OnceConflict<Id>>,
    block_imports: Vec<DirectiveSite<Id>>,
}

impl<Id> Default for OncePlan<Id> {
    fn default() -> Self {
        Self {
            prelude: Vec::new(),
            sites: FxHashMap::default(),
            inline_files: FxHashSet::default(),
            conflicts: Vec::new(),
            block_imports: Vec::new(),
        }
    }
}

impl<Id: Copy + Eq + Hash> OncePlan<Id> {
    pub fn new(graph: &impl ProgramGraph<Id = Id>) -> Self {
        let mut census = Census::default();

        census.walk(graph, graph.entry());

        let mut placement = Placement {
            census: &census,
            plan: Self::default(),
            prelude_files: FxHashSet::default(),
            runs: FxHashMap::default(),
            load_stack: FxHashSet::default(),
            modules: FxHashSet::default(),
            stack: Vec::new(),
            block_uses: FxHashMap::default(),
        };

        placement.walk(graph, graph.entry(), Context::Main, true, &mut Vec::new());

        let Placement {
            mut plan,
            block_uses,
            ..
        } = placement;

        for target in &census.targets {
            let (target, sites) = (*target, &census.sites[target]);
            let is_native = census.native_files.contains(&target);
            let uses = census.uses.get(&target).copied().unwrap_or_default();

            if is_native && uses > 0 {
                plan.conflicts.push(OnceConflict::MixedLoad {
                    target,
                    sites: sites.clone(),
                });
            } else if uses > 1
                && let Some(block_sites) = block_uses.get(&target)
            {
                plan.conflicts.push(OnceConflict::IncludeOnceInBlock {
                    target,
                    sites: sites.clone(),
                    block_sites: block_sites.clone(),
                });
            }

            if !is_native && uses > 1 {
                plan.inline_files.insert(target);
            }
        }

        plan
    }

    /// Files that run at program start, in order.
    #[must_use]
    pub fn prelude(&self) -> &[Id] {
        &self.prelude
    }

    #[must_use]
    pub fn site(&self, file: Id, node: NodeId) -> Option<&OnceSite<Id>> {
        self.sites.get(&DirectiveSite { file, node })
    }

    /// The file's code belongs in the program's output rather than a separate `import_code` file.
    #[must_use]
    pub fn is_inline(&self, file: Id) -> bool {
        self.inline_files.contains(&file)
    }

    #[must_use]
    pub fn conflicts(&self) -> &[OnceConflict<Id>] {
        &self.conflicts
    }

    /// `import_code` in a function or block of the main program: Grey Hack inserts the file there.
    #[must_use]
    pub fn block_imports(&self) -> &[DirectiveSite<Id>] {
        &self.block_imports
    }
}

struct Census<Id> {
    uses: FxHashMap<Id, usize>,
    native_files: FxHashSet<Id>,
    sites: FxHashMap<Id, Vec<DirectiveSite<Id>>>,
    targets: Vec<Id>,
    file_visits: FxHashSet<Id>,
    stack: Vec<Id>,
}

impl<Id> Default for Census<Id> {
    fn default() -> Self {
        Self {
            targets: Vec::new(),
            uses: FxHashMap::default(),
            native_files: FxHashSet::default(),
            sites: FxHashMap::default(),
            file_visits: FxHashSet::default(),
            stack: Vec::new(),
        }
    }
}

impl<Id: Copy + Eq + Hash> Census<Id> {
    fn walk(&mut self, graph: &impl ProgramGraph<Id = Id>, file: Id) {
        self.stack.push(file);
        for (node, kind, target) in graph.code_directives(file) {
            if self.stack.contains(&target) {
                continue;
            }

            match kind {
                ImportKind::Include => self.walk(graph, target),
                ImportKind::Import => {
                    if self.file_visits.insert(target) {
                        self.walk(graph, target);
                    }
                }
                ImportKind::IncludeOnce | ImportKind::NativeImport => {
                    let site = DirectiveSite { file, node };
                    let sites = self.sites.entry(target).or_insert_with(|| {
                        self.targets.push(target);

                        Vec::new()
                    });

                    if !sites.contains(&site) {
                        sites.push(site);
                    }

                    if kind == ImportKind::IncludeOnce {
                        *self.uses.entry(target).or_default() += 1;
                    } else {
                        self.native_files.insert(target);
                    }

                    if self.file_visits.insert(target) {
                        self.walk(graph, target);
                    }
                }
                ImportKind::TypeInclude | ImportKind::Inject => {}
            }
        }

        self.stack.pop();
    }

    fn is_single_include(&self, file: Id) -> bool {
        !self.native_files.contains(&file) && self.uses.get(&file) == Some(&1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Context {
    Main,
    Module,
    OnceFile,
}

struct Placement<'a, Id> {
    census: &'a Census<Id>,
    plan: OncePlan<Id>,
    prelude_files: FxHashSet<Id>,
    runs: FxHashMap<Id, Vec<Id>>,
    load_stack: FxHashSet<Id>,
    modules: FxHashSet<Id>,
    stack: Vec<Id>,
    block_uses: FxHashMap<Id, Vec<DirectiveSite<Id>>>,
}

impl<Id: Copy + Eq + Hash> Placement<'_, Id> {
    fn walk(
        &mut self,
        graph: &impl ProgramGraph<Id = Id>,
        file: Id,
        context: Context,
        is_top_level: bool,
        prior_files: &mut Vec<Id>,
    ) {
        let body: FxHashSet<NodeId> = graph.ast(file).body().iter().copied().collect();

        self.stack.push(file);
        for (node, kind, target) in graph.code_directives(file) {
            if self.stack.contains(&target) {
                continue;
            }

            let site = DirectiveSite { file, node };
            let is_site_top_level = is_top_level && body.contains(&node);

            match kind {
                ImportKind::Include => {
                    self.walk(graph, target, context, is_site_top_level, prior_files);
                }
                ImportKind::Import => {
                    if self.modules.insert(target) {
                        self.walk(graph, target, Context::Module, true, &mut Vec::new());
                    }
                }
                ImportKind::IncludeOnce if self.census.is_single_include(target) => {
                    self.plan.sites.insert(site, OnceSite::Include);
                    self.walk(graph, target, context, is_site_top_level, prior_files);
                }
                ImportKind::IncludeOnce | ImportKind::NativeImport => {
                    if !is_site_top_level {
                        if kind == ImportKind::IncludeOnce {
                            let uses = self.block_uses.entry(target).or_default();

                            if !uses.contains(&site) {
                                uses.push(site);
                            }
                        } else if context == Context::Main
                            && !self.plan.block_imports.contains(&site)
                        {
                            self.plan.block_imports.push(site);
                        }
                    }

                    let run = self.load(graph, target);

                    match context {
                        Context::Main => {}
                        Context::Module => {
                            for &file in &run {
                                if self.prelude_files.insert(file) {
                                    self.plan.prelude.push(file);
                                }
                            }
                        }
                        Context::OnceFile => {
                            for &file in &run {
                                if !prior_files.contains(&file) {
                                    prior_files.push(file);
                                }
                            }
                        }
                    }

                    self.plan.sites.insert(site, OnceSite::Run(run));
                }
                ImportKind::TypeInclude | ImportKind::Inject => {}
            }
        }

        self.stack.pop();
    }

    /// Dependencies precede the file.
    fn load(&mut self, graph: &impl ProgramGraph<Id = Id>, file: Id) -> Vec<Id> {
        if let Some(run) = self.runs.get(&file) {
            return run.clone();
        }

        if !self.load_stack.insert(file) {
            return Vec::new();
        }

        let mut run = Vec::new();

        self.walk(graph, file, Context::OnceFile, true, &mut run);
        run.retain(|&prior| prior != file);
        run.push(file);
        self.runs.insert(file, run.clone());

        run
    }
}
