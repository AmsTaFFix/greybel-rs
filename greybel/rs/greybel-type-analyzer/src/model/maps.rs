use indexmap::IndexMap;
use meta_utils::BaseType;
use rustc_hash::{FxHashMap, FxHashSet};

use super::{
    CallContextId, CustomType, Dependency, DocumentIndex, Key, KeyRef, MapData, MapId, MapOrigin,
    SemanticModel, Site, SlotId, SlotList, TypeDefinition, TypeNameId, TypeNameKind, TypeScope,
};
use crate::types::{ApiFunction, TypeId, TypeTable};

impl SemanticModel {
    #[must_use]
    pub fn map(&self, id: MapId) -> &MapData {
        &self.maps[id.index()]
    }

    /// `map` for a reader of all its entries.
    pub(crate) fn map_with_entries(&self, id: MapId) -> &MapData {
        self.add_read(|| Dependency::Entries(id));

        self.map(id)
    }

    /// The entry of the map itself, not of its parents.
    pub(crate) fn own_entry(&self, map: MapId, key: KeyRef<'_>) -> Option<SlotId> {
        let slot = self.map(map).own_entry(key);

        if slot.is_none() {
            self.add_absent_entry_read(map, key);
        }

        slot
    }

    pub(crate) fn add_dynamic_write(&mut self, id: MapId, site: Site) {
        self.maps[id.index()].dynamic_write.get_or_insert(site);
    }

    pub(crate) fn map_count(&self) -> usize {
        self.maps.len()
    }

    pub fn maps(&self) -> impl Iterator<Item = MapId> + use<'_> {
        (0..self.maps.len())
            .map(MapId::new)
            .filter(|&id| self.map(id).context.is_none())
    }

    /// The entries of all maps except scopes, including the maps of a call context, which `maps` omits.
    pub(crate) fn map_entries(&self) -> impl Iterator<Item = (&Key, SlotId)> {
        self.maps
            .iter()
            .filter(|map| !matches!(map.origin, MapOrigin::Scope(_)))
            .flat_map(|map| map.entries.iter().map(|(key, &slot)| (key, slot)))
    }

    pub(crate) fn map_of(&self, origin: MapOrigin) -> Option<MapId> {
        self.map_ids.get(&(origin, None)).copied()
    }

    pub(crate) fn insert_map(&mut self, origin: MapOrigin) -> MapId {
        self.insert_map_in(origin, None)
    }

    pub(crate) fn insert_map_in(
        &mut self,
        origin: MapOrigin,
        context: Option<CallContextId>,
    ) -> MapId {
        if let Some(&id) = self.map_ids.get(&(origin, context)) {
            return id;
        }

        let id = MapId::new(self.maps.len());
        let isa = self.add_slot();
        let dynamic_key = self.add_slot();
        let dynamic_value = self.add_slot();

        self.maps.push(MapData {
            origin,
            context,
            isa,
            entries: IndexMap::default(),
            dynamic_key,
            dynamic_value,
            dynamic_write: None,
        });
        self.map_ids.insert((origin, context), id);
        if let MapOrigin::Instance(class) = origin {
            self.add_change(|| Dependency::Class(class));
        }

        if let MapOrigin::Scope(scope) = origin {
            let variables = &self.variables[scope.index()];
            let names = &self.names;
            let entries = &mut self.maps[id.index()].entries;

            for (&name, &slot) in variables {
                entries.insert(
                    Key::String(names[name.index()].clone().into_boxed_str()),
                    slot,
                );
            }
        }

        id
    }

    #[must_use]
    pub fn prototype(&self, base: BaseType) -> Option<MapId> {
        self.map_ids
            .get(&(MapOrigin::Prototype(base), None))
            .copied()
    }

    pub(crate) fn singleton_type(&self, function: ApiFunction) -> Option<TypeId> {
        if function.origin != BaseType::General.as_str() {
            return None;
        }

        self.singleton_types.get(function.name).copied()
    }

    pub(crate) fn insert_singleton_type(&mut self, function: &'static str, ty: TypeId) {
        self.singleton_types.insert(function, ty);
    }

    pub(crate) fn insert_entry(&mut self, map: MapId, key: KeyRef<'_>) -> SlotId {
        if let (MapOrigin::Scope(scope), Some(name)) = (self.map(map).origin, key.as_str()) {
            let name = self.insert_name(name);

            return self.insert_variable_by_id(scope, name);
        }

        if let Some(&slot) = self.maps[map.index()].entries.get(&key) {
            return slot;
        }

        let slot = self.add_slot();

        self.maps[map.index()].entries.insert(key.to_key(), slot);
        self.add_entry_change(map, key);

        slot
    }

    #[must_use]
    pub fn isa_chain(&self, types: &TypeTable, map: MapId) -> Vec<MapId> {
        let mut lineage = Vec::new();
        let mut visited_maps = FxHashSet::default();
        let mut map_stack = vec![map];

        while let Some(map) = map_stack.pop() {
            if !visited_maps.insert(map) {
                continue;
            }

            lineage.push(map);

            let parent = self.slot_type(self.map(map).isa);
            let parents: Vec<MapId> = types.object_maps(parent).collect();

            map_stack.extend(parents.into_iter().rev());
        }

        lineage
    }

    #[must_use]
    pub(crate) fn visible_entry_slots(
        &self,
        types: &TypeTable,
        map: MapId,
        key: KeyRef<'_>,
    ) -> SlotList {
        let mut current = map;

        for _ in 0..=self.maps.len() {
            let data = self.map(current);

            if let Some(slot) = self.own_entry(current, key) {
                return SlotList::One(slot);
            }

            let parent = self.slot_type(data.isa);

            match types.object_map(parent) {
                Some(next) => current = next,
                None if types.object_maps(parent).next().is_none() => return SlotList::Empty,
                None => break,
            }
        }

        let mut slots = SlotList::Empty;
        let mut visited_maps = FxHashSet::default();
        let mut map_stack = vec![map];

        while let Some(map) = map_stack.pop() {
            if !visited_maps.insert(map) {
                continue;
            }

            let data = self.map(map);

            match self.own_entry(map, key) {
                Some(slot) => slots.add(slot),
                None => map_stack.extend(types.object_maps(self.slot_type(data.isa))),
            }
        }

        slots
    }

    #[must_use]
    pub(crate) fn override_slots(&self, types: &TypeTable, slots: &[SlotId]) -> Vec<SlotId> {
        // A declared member lives on the declared type's own map, a `MapOrigin::Custom` map `class_maps`
        // does not cover (it is not itself a class or instance); `hierarchy_maps` adds it back, the same
        // union `member_entries` already uses for member lookups.
        let mut owners: Vec<(MapId, KeyRef<'_>)> = self
            .hierarchy_maps()
            .flat_map(|map| {
                self.map(map)
                    .entries
                    .iter()
                    .filter(|&(key, slot)| slots.contains(slot) && Self::is_member(key))
                    .map(move |(key, _)| (map, key.as_key_ref()))
            })
            .collect();
        let mut slots = slots.to_vec();

        if owners.is_empty() {
            return slots;
        }

        let chains: FxHashMap<MapId, Vec<MapId>> = self
            .hierarchy_maps()
            .map(|map| (map, self.isa_chain(types, map)))
            .collect();
        let mut next = 0;

        while let Some(&(owner, key)) = owners.get(next) {
            next += 1;

            let ancestors = &chains[&owner];

            for (&map, chain) in &chains {
                let Some(&slot) = self.map(map).entries.get(&key) else {
                    continue;
                };
                let is_related = chain.contains(&owner) || ancestors.contains(&map);

                if is_related && !owners.contains(&(map, key)) {
                    owners.push((map, key));

                    if !slots.contains(&slot) {
                        slots.push(slot);
                    }
                }
            }
        }

        slots
    }

    #[must_use]
    pub(crate) fn subclass_slots(
        &self,
        types: &TypeTable,
        receivers: &[MapId],
        key: &str,
    ) -> Vec<SlotId> {
        let key = KeyRef::String(key);

        self.class_maps()
            .filter(|map| !receivers.contains(map))
            .filter_map(|map| {
                let slot = *self.map(map).entries.get(&key)?;
                let chain = self.isa_chain(types, map);

                receivers
                    .iter()
                    .any(|receiver| chain.contains(receiver))
                    .then_some(slot)
            })
            .collect()
    }

    /// Maps of classes and `@extends` declared types, the only kinds with `isa` parentage.
    fn hierarchy_maps(&self) -> impl Iterator<Item = MapId> + use<'_> {
        self.class_maps().chain(
            self.maps()
                .filter(|&map| matches!(self.map(map).origin, MapOrigin::Custom { .. })),
        )
    }

    /// The maps `map`'s `isa` slot names directly: its base class, or the type it `@extends`.
    #[must_use]
    pub(crate) fn direct_super_maps(&self, types: &TypeTable, map: MapId) -> Vec<MapId> {
        types
            .object_maps(self.slot_type(self.map(map).isa))
            .collect()
    }

    /// Maps whose `isa` slot names `map` directly.
    #[must_use]
    pub(crate) fn direct_sub_maps(&self, types: &TypeTable, map: MapId) -> Vec<MapId> {
        self.hierarchy_maps()
            .filter(|&candidate| {
                candidate != map && self.direct_super_maps(types, candidate).contains(&map)
            })
            .collect()
    }

    /// Every map that extends `map`, directly or through another map.
    #[must_use]
    pub(crate) fn descendant_maps(&self, types: &TypeTable, map: MapId) -> Vec<MapId> {
        self.hierarchy_maps()
            .filter(|&candidate| {
                candidate != map && self.isa_chain(types, candidate).contains(&map)
            })
            .collect()
    }

    /// The slots that override a member of `slots` in a strict descendant class.
    #[must_use]
    pub(crate) fn override_descendant_slots(
        &self,
        types: &TypeTable,
        slots: &[SlotId],
    ) -> Vec<SlotId> {
        // Same widening as `override_slots`: a starting slot can be the declared type's own entry, on its
        // `MapOrigin::Custom` map.
        let owners: Vec<(MapId, KeyRef<'_>)> = self
            .hierarchy_maps()
            .flat_map(|map| {
                self.map(map)
                    .entries
                    .iter()
                    .filter(|&(key, slot)| slots.contains(slot) && Self::is_member(key))
                    .map(move |(key, _)| (map, key.as_key_ref()))
            })
            .collect();
        let mut result = Vec::new();

        for &(owner, key) in &owners {
            for descendant in self.descendant_maps(types, owner) {
                let Some(&slot) = self.map(descendant).entries.get(&key) else {
                    continue;
                };

                if !result.contains(&slot) {
                    result.push(slot);
                }
            }
        }

        result
    }

    pub(crate) fn member_entries(&self) -> FxHashMap<SlotId, (MapId, &str)> {
        self.class_maps()
            .chain(self.maps().filter(|&map| self.is_custom_type_map(map)))
            .flat_map(|map| {
                self.map(map)
                    .entries
                    .iter()
                    .filter_map(move |(key, &slot)| {
                        let name = key.as_key_ref().as_str()?;

                        Self::is_member(key).then_some((slot, (map, name)))
                    })
            })
            .collect()
    }

    pub(crate) fn owner_name(&self, map: MapId) -> Option<&str> {
        let class = match self.map(map).origin {
            MapOrigin::Instance(class) => class,
            _ => map,
        };

        self.class_name(class)
    }

    fn class_maps(&self) -> impl Iterator<Item = MapId> + use<'_> {
        self.maps().filter(|&map| {
            matches!(
                self.map(map).origin,
                MapOrigin::Literal(_) | MapOrigin::New(_) | MapOrigin::Instance(_)
            )
        })
    }

    fn is_member(key: &Key) -> bool {
        key.as_key_ref().as_str().is_some() && !key.as_key_ref().is_isa()
    }

    pub fn custom_types(&self) -> impl Iterator<Item = &CustomType> {
        self.custom_types.iter()
    }

    #[must_use]
    pub fn custom_type(&self, document: DocumentIndex, name: &str) -> Option<&CustomType> {
        let id = self
            .type_scope
            .find_kind(document, name, TypeNameKind::Custom)?;

        self.custom_type_of(self.type_scope.get(id).map?)
    }

    #[must_use]
    pub fn custom_type_of(&self, map: MapId) -> Option<&CustomType> {
        self.custom_types().find(|ty| ty.map == map)
    }

    pub(crate) fn add_custom_type(&mut self, ty: CustomType) {
        self.custom_types.push(ty);
    }

    #[must_use]
    pub fn type_scope(&self) -> &TypeScope {
        &self.type_scope
    }

    pub(crate) fn type_scope_mut(&mut self) -> &mut TypeScope {
        &mut self.type_scope
    }

    #[must_use]
    pub fn class_name(&self, map: MapId) -> Option<&str> {
        self.class_declaration(map)
            .map(|id| self.type_scope.get(id).name.as_str())
    }

    #[must_use]
    pub fn class_declaration(&self, map: MapId) -> Option<TypeNameId> {
        self.class_declarations.get(&map).copied()
    }

    pub(crate) fn add_class_declaration(&mut self, map: MapId, id: TypeNameId) {
        self.class_declarations.insert(map, id);
    }

    /// The `type` statements of every analyzed document, in document and source order.
    #[must_use]
    pub fn type_definitions(&self) -> &[TypeDefinition] {
        &self.type_definitions
    }

    pub(crate) fn add_type_definition(&mut self, definition: TypeDefinition) {
        self.type_definitions.push(definition);
    }
}
