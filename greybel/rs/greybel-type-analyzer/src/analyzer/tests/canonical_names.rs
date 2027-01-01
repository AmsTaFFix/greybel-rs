use std::cell::RefCell;
use std::hash::{Hash, Hasher};

use rustc_hash::{FxHashMap, FxHasher};

use crate::analysis::Analysis;
use crate::database::Database;
use crate::model::{FunctionId, MapId, MapOrigin, ScopeId, SemanticModel, Site, SlotId};
use crate::types::{FunctionRef, Type, TypeId};

const MAX_DEPTH: usize = 60;

/// Names a variable or member by the place that creates it, so that two analyses agree on it. A call context and the
/// body of its function share their names, and so do the top levels of all files.
pub(super) struct CanonicalNames<'a> {
    analysis: &'a Analysis,
    documents: Vec<u64>,
    types: RefCell<FxHashMap<TypeId, u64>>,
    slots: FxHashMap<SlotId, u64>,
}

impl<'a> CanonicalNames<'a> {
    pub(super) fn new(analysis: &'a Analysis, db: &Database) -> Self {
        let mut names = Self {
            analysis,
            documents: analysis
                .documents()
                .iter()
                .map(|file| Self::hash(file.uri(db).path()))
                .collect(),
            types: RefCell::default(),
            slots: FxHashMap::default(),
        };

        names.add_slots();

        names
    }

    pub(super) fn hash(value: impl Hash) -> u64 {
        let mut hasher = FxHasher::default();

        value.hash(&mut hasher);

        hasher.finish()
    }

    pub(super) fn slot(&self, slot: SlotId) -> u64 {
        self.slots.get(&slot).copied().unwrap_or_default()
    }

    /// The place that creates the variable or member, for a report.
    pub(super) fn describe(&self, slot: SlotId, db: &Database) -> String {
        let model = self.model();
        let place = |site: Site| {
            let file = self.analysis.documents()[site.document as usize];
            let line = file
                .parse(db)
                .ast()
                .map_or(0, |ast| ast.lines().line(ast.span(site.node).start) + 1);

            format!("{}:{line}", file.uri(db).path())
        };
        let function = model.all_functions().find(|&function| {
            model
                .variables(ScopeId::Function(function))
                .any(|(_, variable)| variable == slot)
        });

        if let Some(function) = function {
            return format!("a variable of {}", place(model.function(function).site));
        }

        (0..model.map_count())
            .map(|map| model.map(MapId::new(map)))
            .find(|map| map.entries.values().any(|&entry| entry == slot))
            .map_or_else(String::new, |map| match map.origin {
                MapOrigin::Literal(site) | MapOrigin::New(site) | MapOrigin::Iteration(site) => {
                    format!("a member of the map at {}", place(site))
                }
                origin => format!("a member of {origin:?}"),
            })
    }

    fn model(&self) -> &'a SemanticModel {
        self.analysis.model()
    }

    fn add_slots(&mut self) {
        let model = self.model();
        let functions: Vec<FunctionId> = model.all_functions().collect();
        let scopes = functions.iter().copied().map(ScopeId::Function);

        for scope in std::iter::once(ScopeId::Global).chain(scopes) {
            let name = self.scope(scope);

            for (variable, slot) in model.variables(scope) {
                self.add(slot, (1, name, variable));
            }
        }

        for function in functions {
            let (name, data) = (self.function(function), model.function(function));

            self.add(data.receiver_slot, (2, name));
            self.add(data.return_slot, (3, name));
        }

        for map in (0..model.map_count()).map(MapId::new) {
            let (name, data) = (self.map(map, 0), model.map(map));

            for (key, &slot) in &data.entries {
                self.add(slot, (4, name, key));
            }

            self.add(data.isa, (5, name));
            self.add(data.dynamic_key, (6, name));
            self.add(data.dynamic_value, (7, name));
        }
    }

    fn add(&mut self, slot: SlotId, name: impl Hash) {
        self.slots.entry(slot).or_insert_with(|| Self::hash(name));
    }

    fn site(&self, site: Site) -> u64 {
        Self::hash((self.documents[site.document as usize], site.node))
    }

    fn function(&self, function: FunctionId) -> u64 {
        self.site(self.model().function(function).site)
    }

    fn scope(&self, scope: ScopeId) -> u64 {
        match scope {
            ScopeId::Function(function) if !self.model().is_module_scope(function) => {
                self.function(function)
            }
            _ => 0,
        }
    }

    fn map(&self, map: MapId, depth: usize) -> u64 {
        if depth > MAX_DEPTH {
            return 0;
        }

        let model = self.model();
        let document = |document: u32| self.documents[document as usize];

        match model.map(map).origin {
            MapOrigin::Prototype(base) => Self::hash((1, base.as_str())),
            MapOrigin::Literal(site) | MapOrigin::New(site) | MapOrigin::Iteration(site) => {
                Self::hash((2, self.site(site)))
            }
            MapOrigin::Module(index) => Self::hash((3, document(index))),
            MapOrigin::Exports(index) => Self::hash((4, document(index))),
            MapOrigin::Singleton(name) => Self::hash((5, name)),
            MapOrigin::Custom {
                name,
                document: index,
            } => Self::hash((6, model.name(name), document(index))),
            MapOrigin::NestedKey { owner, name } => {
                Self::hash((7, self.map(owner, depth + 1), model.name(name)))
            }
            MapOrigin::GenericInstance(id) => {
                let instance = model.generic_instance(id);
                let arguments: Vec<u64> = instance
                    .arguments
                    .iter()
                    .map(|&argument| self.ty(argument, depth + 1))
                    .collect();

                Self::hash((8, self.map(instance.generic, depth + 1), arguments))
            }
            MapOrigin::Instance(class) => Self::hash((9, self.map(class, depth + 1))),
            MapOrigin::Scope(scope) => Self::hash((10, self.scope(scope))),
        }
    }

    fn ty(&self, ty: TypeId, depth: usize) -> u64 {
        if let Some(&name) = self.types.borrow().get(&ty) {
            return name;
        }

        let name = match self.analysis.types().get(ty) {
            Type::List(item) => Self::hash((1, self.ty(*item, depth + 1))),
            Type::Map { key, value } => {
                Self::hash((2, self.ty(*key, depth + 1), self.ty(*value, depth + 1)))
            }
            Type::Object(map) => Self::hash((3, self.map(*map, depth + 1))),
            Type::Function(FunctionRef::Body(function)) => {
                Self::hash((4, self.function(*function)))
            }
            Type::Union(variants) => {
                let mut variants: Vec<u64> = variants
                    .iter()
                    .map(|&variant| self.ty(variant, depth + 1))
                    .collect();

                variants.sort_unstable();

                Self::hash((5, variants))
            }
            _ => Self::hash((6, self.analysis.display(ty).to_string())),
        };

        self.types.borrow_mut().insert(ty, name);

        name
    }
}
