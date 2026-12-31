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
    readonly_members: FxHashSet<(MapId, Box<str>)>,
    optional_members: FxHashSet<(MapId, Box<str>)>,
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
            self.readonly_members.insert((map, name.into()));
        }

        if optional {
            self.optional_members.insert((map, name.into()));
        }
    }

    pub(crate) fn has_readonly_members(&self) -> bool {
        !self.readonly_members.is_empty()
    }

    pub(crate) fn is_readonly_member(&self, map: MapId, name: &str) -> bool {
        self.readonly_members.contains(&(map, name.into()))
    }

    pub(crate) fn has_optional_members(&self) -> bool {
        !self.optional_members.is_empty()
    }

    pub(crate) fn is_optional_member(&self, map: MapId, name: &str) -> bool {
        self.optional_members.contains(&(map, name.into()))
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
