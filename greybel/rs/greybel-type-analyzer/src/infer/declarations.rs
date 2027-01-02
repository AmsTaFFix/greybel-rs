use rustc_hash::{FxHashMap, FxHashSet};

use super::constant::ConstantTable;
use super::custom::TypeDeclaration;
use super::validation::{ClassTable, LiteralTable};
use crate::annotation::TypeExpr;
use crate::layer::{LayeredMap, LayeredSet};
use crate::model::{Dependency, FunctionId, MapId, SemanticModel, Site, SlotId, TypeNameId};
use crate::types::{TypeId, TypeTable};

#[derive(Default)]
pub(crate) struct DeclarationTable {
    pub custom_types: Vec<TypeDeclaration>,
    type_aliases: LayeredMap<TypeNameId, TypeAlias>,
    alias_stack: Vec<TypeNameId>,
    readonly_members: MemberTable,
    optional_members: MemberTable,
    /// Written types of the properties of declared types.
    pub property_types: LayeredMap<SlotId, TypeId>,
    /// The trusted functions whose place another function takes, by that function.
    contracts: LayeredMap<FunctionId, Vec<FunctionId>>,
    /// Written types of variables and parameters.
    pub variable_types: LayeredMap<SlotId, TypeId>,
    pub enum_types: FxHashMap<TypeNameId, TypeId>,
    /// Statement type IDs by syntax site.
    pub statement_types: FxHashMap<Site, TypeNameId>,
    pub class_maps: FxHashMap<TypeNameId, Vec<MapId>>,
    /// The `new self` of each class's generated `create`, whose instance gets the class's `classID`.
    pub class_create_sites: FxHashSet<Site>,
    pub anonymous_classes: FxHashSet<MapId>,
    pub literals: LiteralTable,
    pub constants: ConstantTable,
    pub class_statements: ClassTable,
    classes: LayeredSet<MapId>,
    opaque_call_maps: LayeredSet<MapId>,
}

/// Members by name: most names have none, which a lookup tells before it needs the maps of a type.
#[derive(Debug, Clone, Default)]
pub(crate) struct MemberTable(LayeredMap<Box<str>, FxHashSet<MapId>>);

impl MemberTable {
    pub(crate) fn insert(&mut self, map: MapId, name: &str) {
        self.0.get_or_default(name.into()).insert(map);
    }

    pub(crate) fn maps(&self, name: &str) -> Option<&FxHashSet<MapId>> {
        self.0.get(name)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct TypeAlias {
    pub parameters: Vec<String>,
    pub ty: TypeExpr,
}

impl DeclarationTable {
    pub(crate) fn insert_alias(&mut self, id: TypeNameId, alias: TypeAlias) {
        self.type_aliases.insert(id, alias);
    }

    pub(crate) fn alias(&self, id: TypeNameId) -> Option<&TypeAlias> {
        self.type_aliases.get(&id)
    }

    pub(crate) fn is_in_alias(&self, id: TypeNameId) -> bool {
        self.alias_stack.contains(&id)
    }

    pub(crate) fn enter_alias(&mut self, id: TypeNameId) {
        self.alias_stack.push(id);
    }

    pub(crate) fn exit_alias(&mut self) {
        self.alias_stack.pop();
    }

    pub(crate) fn add_member_flags(
        &mut self,
        map: MapId,
        name: &str,
        readonly: bool,
        optional: bool,
    ) {
        if readonly {
            self.readonly_members.insert(map, name);
        }

        if optional {
            self.optional_members.insert(map, name);
        }
    }

    /// The maps that declare a readonly member `name`.
    pub(crate) fn readonly_member_maps(&self, name: &str) -> Option<&FxHashSet<MapId>> {
        self.readonly_members.maps(name)
    }

    /// The maps that declare an optional member `name`.
    pub(crate) fn optional_member_maps(&self, name: &str) -> Option<&FxHashSet<MapId>> {
        self.optional_members.maps(name)
    }

    pub(crate) fn is_optional_member(&self, map: MapId, name: &str) -> bool {
        self.optional_member_maps(name)
            .is_some_and(|maps| maps.contains(&map))
    }

    /// Returns whether the contract is new.
    pub(crate) fn add_contract(&mut self, stand_in: FunctionId, contract: FunctionId) -> bool {
        if self.contracts(stand_in).contains(&contract) {
            return false;
        }

        self.contracts.get_or_default(stand_in).push(contract);

        true
    }

    pub(crate) fn contracts(&self, stand_in: FunctionId) -> &[FunctionId] {
        self.contracts.get(&stand_in).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn is_opaque_call_map(&self, model: &SemanticModel, map: MapId) -> bool {
        model.add_read(|| Dependency::OpaqueCall(map));

        self.opaque_call_maps.contains(&map)
    }

    pub(crate) fn add_opaque_call_map(&mut self, model: &mut SemanticModel, map: MapId) -> bool {
        let is_new = self.opaque_call_maps.insert(map);

        if is_new {
            model.add_change(|| Dependency::OpaqueCall(map));
        }

        is_new
    }

    /// The declarations of the files that later programs share, which have neither classes nor enumerations.
    pub(crate) fn into_shared(mut self) -> Self {
        self.type_aliases.share();
        self.readonly_members.0.share();
        self.optional_members.0.share();
        self.property_types.share();
        self.contracts.share();
        self.variable_types.share();
        self.classes.share();
        self.opaque_call_maps.share();
        self.constants.share();

        Self {
            type_aliases: self.type_aliases,
            readonly_members: self.readonly_members,
            optional_members: self.optional_members,
            property_types: self.property_types,
            contracts: self.contracts,
            variable_types: self.variable_types,
            classes: self.classes,
            opaque_call_maps: self.opaque_call_maps,
            constants: self.constants,
            ..Self::default()
        }
    }

    /// A copy of declarations from `into_shared`.
    pub(crate) fn copy_shared(&self) -> Self {
        Self {
            type_aliases: self.type_aliases.clone(),
            readonly_members: self.readonly_members.clone(),
            optional_members: self.optional_members.clone(),
            property_types: self.property_types.clone(),
            contracts: self.contracts.clone(),
            variable_types: self.variable_types.clone(),
            classes: self.classes.clone(),
            opaque_call_maps: self.opaque_call_maps.clone(),
            constants: self.constants.clone(),
            ..Self::default()
        }
    }

    pub(crate) fn add_instance_classes(
        &mut self,
        model: &mut SemanticModel,
        types: &TypeTable,
        instance: MapId,
    ) -> bool {
        let mut has_changes = false;

        for class in model.isa_chain(types, instance) {
            if class != instance && self.classes.insert(class) {
                model.add_change(|| Dependency::Class(class));
                has_changes = true;
            }
        }

        has_changes
    }

    pub(crate) fn is_class(&self, model: &SemanticModel, map: MapId) -> bool {
        model.add_read(|| Dependency::Class(map));

        self.classes.contains(&map)
    }
}
