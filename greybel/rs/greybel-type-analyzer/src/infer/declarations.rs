use rustc_hash::{FxHashMap, FxHashSet};

use super::constant::ConstantTable;
use super::custom::TypeDeclaration;
use super::validation::{ClassTable, LiteralTable};
use crate::annotation::TypeExpr;
use crate::model::{MapId, SemanticModel, Site, SlotId, TypeNameId};
use crate::types::{TypeId, TypeTable};

#[derive(Default)]
pub(crate) struct DeclarationTable {
    pub custom_types: Vec<TypeDeclaration>,
    type_aliases: FxHashMap<TypeNameId, TypeAlias>,
    alias_stack: Vec<TypeNameId>,
    readonly_members: MemberTable,
    optional_members: MemberTable,
    pub property_slots: FxHashSet<SlotId>,
    /// Written types of variables and parameters.
    pub variable_types: FxHashMap<SlotId, TypeId>,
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
    classes: FxHashSet<MapId>,
    pub opaque_call_maps: FxHashSet<MapId>,
}

/// Members by name: most names have none, which a lookup tells before it needs the maps of a type.
#[derive(Debug, Default)]
pub(crate) struct MemberTable(FxHashMap<Box<str>, FxHashSet<MapId>>);

impl MemberTable {
    pub(crate) fn insert(&mut self, map: MapId, name: &str) {
        self.0.entry(name.into()).or_default().insert(map);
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

    pub(crate) fn add_instance_classes(
        &mut self,
        model: &SemanticModel,
        types: &TypeTable,
        instance: MapId,
    ) -> bool {
        let mut has_changes = false;

        for class in model.isa_chain(types, instance) {
            if class != instance && self.classes.insert(class) {
                has_changes = true;
            }
        }

        has_changes
    }

    pub(crate) fn is_class(&self, map: MapId) -> bool {
        self.classes.contains(&map)
    }
}
