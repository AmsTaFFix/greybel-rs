use super::{Dependency, FunctionId, Key, MapOrigin, NameId, ScopeId, SemanticModel, Site, SlotId};
use crate::types::{TypeId, TypeTable};

impl SemanticModel {
    #[must_use]
    pub fn slot_type(&self, slot: SlotId) -> TypeId {
        self.known_slot_type(slot).unwrap_or(TypeId::UNKNOWN)
    }

    #[must_use]
    pub fn known_slot_type(&self, slot: SlotId) -> Option<TypeId> {
        self.add_slot_read(slot);

        self.slots[slot.index()]
    }

    pub(crate) fn replace_slot_type(&mut self, slot: SlotId, ty: TypeId) -> bool {
        let is_different = self.slots[slot.index()] != Some(ty);

        self.slots[slot.index()] = Some(ty);
        if is_different {
            self.add_change(|| Dependency::SlotType(slot));
        }

        is_different
    }

    /// `known_slot_type` for a write, which is no reason to run the writer again when the type changes.
    pub(crate) fn written_slot_type(&self, slot: SlotId) -> Option<TypeId> {
        self.slots[slot.index()]
    }

    pub(crate) fn add_slot(&mut self) -> SlotId {
        let id = SlotId::new(self.slots.len());

        self.slots.push(None);

        id
    }

    pub(crate) fn widen(&mut self, types: &mut TypeTable, slot: SlotId, ty: TypeId) -> bool {
        let current = self.slots[slot.index()];
        let next_type = match current {
            Some(current) => types.union(current, ty),
            None if ty == TypeId::UNKNOWN => return false,
            None => ty,
        };

        let is_different = current != Some(next_type);

        self.slots[slot.index()] = Some(next_type);
        if is_different {
            self.add_change(|| Dependency::SlotType(slot));
        }

        is_different
    }

    #[must_use]
    pub fn variable(&self, scope: ScopeId, name: &str) -> Option<SlotId> {
        self.variable_by_id(scope, self.name_id(name)?)
    }

    pub(crate) fn variable_by_id(&self, scope: ScopeId, name: NameId) -> Option<SlotId> {
        if scope == ScopeId::Global {
            self.add_read(|| Dependency::Global(name));
        }

        self.variables[scope.index()].get(&name).copied()
    }

    /// Whether `slot`, to which `name` was resolved, is a global.
    pub(crate) fn is_global_variable(&self, name: NameId, slot: SlotId) -> bool {
        self.variables[ScopeId::Global.index()].get(&name) == Some(&slot)
    }

    /// Whether any scope has a variable `name`.
    pub(crate) fn has_variable(&self, name: NameId) -> bool {
        self.variables
            .iter()
            .any(|variables| variables.contains_key(&name))
    }

    pub(crate) fn insert_variable(&mut self, scope: ScopeId, name: &str) -> SlotId {
        let name = self.insert_name(name);

        self.insert_variable_by_id(scope, name)
    }

    pub(crate) fn insert_variable_by_id(&mut self, scope: ScopeId, name: NameId) -> SlotId {
        if let Some(slot) = self.variable_by_id(scope, name) {
            return slot;
        }

        let map = self.map_of(MapOrigin::Scope(scope));
        let key = map.map(|_| Key::String(self.name(name).into()));
        let entry = match (map, &key) {
            (Some(map), Some(key)) => self.maps[map.index()]
                .entries
                .get(&key.as_key_ref())
                .copied(),
            _ => None,
        };
        let slot = match entry {
            Some(slot) => slot,
            None => self.add_slot(),
        };

        self.variables[scope.index()].insert(name, slot);
        if entry.is_none()
            && let (Some(map), Some(key)) = (map, key)
        {
            self.add_entry_change(map, key.as_key_ref());
            self.maps[map.index()].entries.insert(key, slot);
        }

        if scope == ScopeId::Global {
            self.add_change(|| Dependency::Global(name));
        }

        slot
    }

    pub fn variables(&self, scope: ScopeId) -> impl Iterator<Item = (&str, SlotId)> {
        self.variables[scope.index()]
            .iter()
            .map(|(&name, &slot)| (self.name(name), slot))
    }

    /// Whether `slot` is a variable of a function, not of the top level of a file.
    pub(crate) fn is_function_variable(&self, slot: SlotId) -> bool {
        self.functions().any(|function| {
            !self.module_scopes.contains(&function)
                && self
                    .variables(ScopeId::Function(function))
                    .any(|(_, variable)| variable == slot)
        })
    }

    pub(crate) fn variable_names(&self, scope: ScopeId) -> impl Iterator<Item = NameId> {
        self.variables[scope.index()].keys().copied()
    }

    /// `true` at the index of each variable of a call context, which stands for one of the function that is called.
    pub(crate) fn context_variable_slots(&self) -> Vec<bool> {
        let mut slots = vec![false; self.slots.len()];

        for function in (0..self.functions.len()).map(FunctionId::new) {
            if self.function(function).context.is_some() {
                for slot in self.variables[ScopeId::Function(function).index()].values() {
                    slots[slot.index()] = true;
                }
            }
        }

        slots
    }

    pub(crate) fn variable_count(&self, scope: ScopeId) -> usize {
        self.variables[scope.index()].len()
    }

    #[must_use]
    pub fn outer_scope(&self, scope: ScopeId) -> ScopeId {
        match scope {
            ScopeId::Function(function) => self.function(function).outer_scope,
            ScopeId::Global => ScopeId::Global,
        }
    }

    pub fn visible_scopes(&self, scope: ScopeId) -> impl Iterator<Item = ScopeId> + use<> {
        let outer = self.outer_scope(scope);
        let outer = (outer != scope).then_some(outer);
        let global =
            (scope != ScopeId::Global && outer != Some(ScopeId::Global)).then_some(ScopeId::Global);

        [Some(scope), outer, global].into_iter().flatten()
    }

    pub(crate) fn add_module_scope(&mut self, site: Site) -> ScopeId {
        let function = self.add_function(site, ScopeId::Global, None);

        self.module_scopes.insert(function);

        ScopeId::Function(function)
    }

    pub(crate) fn is_module_scope(&self, function: FunctionId) -> bool {
        self.module_scopes.contains(&function)
    }

    /// The function directly below the top level of the imported module the scope is in, with that top level.
    pub(crate) fn module_function(&self, scope: ScopeId) -> Option<(FunctionId, ScopeId)> {
        let mut scope = scope;

        while let ScopeId::Function(function) = scope {
            let outer = self.outer_scope(scope);

            if let ScopeId::Function(outer_function) = outer
                && self.module_scopes.contains(&outer_function)
            {
                return Some((function, outer));
            }

            scope = outer;
        }

        None
    }

    /// The function scopes two or more levels above the scope, below its module's top level.
    pub(crate) fn unreachable_scopes(
        &self,
        scope: ScopeId,
    ) -> impl Iterator<Item = FunctionId> + '_ {
        let mut current = self.outer_scope(self.outer_scope(scope));

        std::iter::from_fn(move || match current {
            ScopeId::Function(function) if !self.module_scopes.contains(&function) => {
                current = self.outer_scope(current);

                Some(function)
            }
            _ => None,
        })
    }

    #[must_use]
    pub fn resolve_variable(&self, scope: ScopeId, name: &str) -> Option<SlotId> {
        self.visible_variables(scope, self.name_id(name)?).next()
    }

    pub(crate) fn visible_variables(
        &self,
        scope: ScopeId,
        name: NameId,
    ) -> impl Iterator<Item = SlotId> + '_ {
        self.visible_scopes(scope)
            .filter_map(move |scope| self.variable_by_id(scope, name))
    }

    #[must_use]
    pub fn name(&self, id: NameId) -> &str {
        &self.names[id.index()]
    }

    #[must_use]
    pub fn name_id(&self, name: &str) -> Option<NameId> {
        self.name_ids.get(name).copied()
    }

    pub(crate) fn insert_name(&mut self, name: &str) -> NameId {
        if let Some(&id) = self.name_ids.get(name) {
            return id;
        }

        let id = NameId::new(self.names.len());

        self.names.push(name.to_owned());
        self.name_ids.insert(name.to_owned(), id);

        id
    }
}
