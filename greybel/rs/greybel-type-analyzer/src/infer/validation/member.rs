use greybel_core::{NodeId, NodeKind};
use meta_utils::BaseType;
use rustc_hash::FxHashSet;

use crate::diagnostic::DiagnosticKind;
use crate::ide::NameComparison;
use crate::infer::Inference;
use crate::infer::call::CallSite;
use crate::model::{KeyRef, MapId, MapOrigin};
use crate::types::{Type, TypeId};

impl Inference<'_> {
    /// A flow fact for `access`, such as from a `hasIndex` guard, proves that the key exists.
    pub(crate) fn validate_member(
        &mut self,
        access: NodeId,
        node: NodeId,
        base: TypeId,
        key: KeyRef<'_>,
    ) {
        if !self.is_missing_member(base, key) || self.member_fact(access, Some(base)).is_some() {
            return;
        }

        let message = match (key, self.find_declared_type_name(base)) {
            (KeyRef::String(name), Some(type_name)) => format!(
                "Cannot find \"{name}\" in \"{type_name}\"{}",
                self.format_suggestion(base, name)
            ),
            (KeyRef::String(name), None) => format!("Cannot find \"{name}\" in this map."),
            (KeyRef::Number(bits), _) => {
                format!("Cannot find \"{}\" in this map.", f64::from_bits(bits))
            }
        };

        self.report(DiagnosticKind::UnknownMember, node, message);
    }

    fn find_declared_type_name(&self, ty: TypeId) -> Option<String> {
        let mut variants = self.types.variants(ty);
        let (Some(variant), None) = (variants.next(), variants.next()) else {
            return None;
        };
        let Type::Object(map) = *self.types.get(variant) else {
            return None;
        };
        let type_map = match self.model.map(map).origin {
            MapOrigin::Custom { .. } => map,
            MapOrigin::GenericInstance(id) => self.model.generic_instance(id).generic,
            _ => return None,
        };

        self.model
            .custom_type_of(type_map)
            .map(|declared_type| declared_type.name.clone())
    }

    fn format_suggestion(&mut self, base: TypeId, name: &str) -> String {
        let members: Vec<String> = self
            .lookup()
            .members(base)
            .into_iter()
            .map(|member| member.name)
            .collect();

        match NameComparison::new(name)
            .closest(members.iter().map(String::as_str))
            .as_slice()
        {
            [] => ".".to_owned(),
            names => format!(
                "; did you mean {}?",
                names
                    .iter()
                    .map(|name| format!("`{name}`"))
                    .collect::<Vec<_>>()
                    .join(" or ")
            ),
        }
    }

    /// Primitive values accept only API and prototype-extension members; other names fail at runtime.
    pub(crate) fn validate_value_member(&mut self, node: NodeId, base: TypeId, name: &str) {
        let mut bases: Vec<BaseType> = Vec::new();

        for variant in self.types.variants(base).collect::<Vec<_>>() {
            match self.types.get(variant).base_type() {
                Some(base @ (BaseType::String | BaseType::List | BaseType::Number)) => {
                    if !bases.contains(&base) {
                        bases.push(base);
                    }
                }
                _ => return,
            }
        }

        if bases.is_empty()
            || bases.iter().any(|&base| {
                self.is_open_prototype(base) || self.lookup().has_base_member(base, name)
            })
        {
            return;
        }

        let kinds: Vec<&str> = bases.iter().map(|base| base.as_str()).collect();
        let suggestion = self.format_suggestion(base, name);

        self.report(
            DiagnosticKind::UnknownMember,
            node,
            format!(
                "Cannot find \"{name}\" in {} values{suggestion}",
                kinds.join(" or ")
            ),
        );
    }

    fn is_open_prototype(&self, base: BaseType) -> bool {
        self.model.prototype(base).is_some_and(|map| {
            self.model
                .known_slot_type(self.model.map(map).dynamic_value)
                .is_some()
                || self.declarations.is_opaque_call_map(&self.model, map)
        })
    }

    pub(crate) fn validate_dynamic_map_method(&mut self, node: NodeId, base: TypeId) {
        let NodeKind::Member(member) = self.ast().kind(node) else {
            return;
        };
        let Some(name) = self.identifier_name(member.identifier) else {
            return;
        };
        let key = KeyRef::String(name);

        if key.is_isa() || self.lookup().has_map_member(key) {
            return;
        }

        let has_dynamic_keys =
            self.types
                .variants(base)
                .any(|variant| match *self.types.get(variant) {
                    Type::Map { .. } => true,
                    Type::Object(map) => {
                        let data = self.model.map(map);

                        self.model.known_slot_type(data.dynamic_value).is_some()
                            && self.model.known_slot_type(data.isa).is_none()
                            && !self.has_member_in_chain(map, key)
                    }
                    _ => false,
                });

        if has_dynamic_keys {
            self.report(
                DiagnosticKind::UnknownMember,
                member.identifier,
                format!(
                    "Map has no \"{name}\" method; use `map[key]` or the map API: `len`, `hasIndex`, `indexes`, `values`, `indexOf`, `remove`, `push`, `pop`, `replace`, `sum` and `shuffle`. A runtime key named \"{name}\" can still be indexed."
                ),
            );
        }
    }

    fn is_missing_member(&mut self, ty: TypeId, key: KeyRef<'_>) -> bool {
        if key.is_isa() {
            return false;
        }

        let is_missing_in_all = self.types.variants(ty).all(|variant| {
            let Type::Object(map) = *self.types.get(variant) else {
                return false;
            };

            self.is_missing_from_chain(map, key)
        });

        is_missing_in_all && ty != TypeId::NEVER && !self.lookup().has_map_member(key)
    }

    fn has_member_in_chain(&self, map: MapId, key: KeyRef<'_>) -> bool {
        if self.model.own_entry(map, key).is_some() {
            return true;
        }

        self.model
            .isa_chain(&self.types, map)
            .into_iter()
            .any(|map| self.model.own_entry(map, key).is_some())
    }

    fn is_missing_from_chain(&self, map: MapId, key: KeyRef<'_>) -> bool {
        let data = self.model.map(map);

        if !self.is_closed(map) || self.model.own_entry(map, key).is_some() {
            return false;
        }

        if self.model.known_slot_type(data.isa).is_none() {
            return true;
        }

        self.model
            .isa_chain(&self.types, map)
            .into_iter()
            .all(|map| self.is_closed(map) && self.model.own_entry(map, key).is_none())
    }

    /// Declared types are closed like map literals; `extends map` names their kind, not an open key set.
    fn is_closed(&self, map: MapId) -> bool {
        let data = self.model.map(map);
        let is_declared = self.is_declared(map);

        (is_declared
            || matches!(
                data.origin,
                MapOrigin::Literal(_) | MapOrigin::New(_) | MapOrigin::Exports(_)
            ))
            && self.model.known_slot_type(data.dynamic_value).is_none()
            && !self.declarations.is_opaque_call_map(&self.model, map)
            && self.model.known_slot_type(data.isa).is_none_or(|isa| {
                self.types
                    .variants(isa)
                    .all(|parent| match *self.types.get(parent) {
                        Type::Object(_) => true,
                        Type::Map { value, .. } => {
                            is_declared && matches!(value, TypeId::ANY | TypeId::UNKNOWN)
                        }
                        _ => false,
                    })
            })
    }

    fn is_declared(&self, map: MapId) -> bool {
        matches!(
            self.model.map(map).origin,
            MapOrigin::Custom { .. } | MapOrigin::GenericInstance(_)
        )
    }

    pub(crate) fn add_opaque_call_maps(&mut self, site: &CallSite<'_>, with_receiver: bool) {
        let mut types: Vec<TypeId> = site.arguments.to_vec();

        if with_receiver {
            types.extend(site.receiver.map(|receiver| receiver.ty));
        }

        let mut checked_types = FxHashSet::default();

        while let Some(ty) = types.pop() {
            if !checked_types.insert(ty) {
                continue;
            }

            match *self.types.get(ty) {
                Type::Object(map) => {
                    if !self.is_declared(map)
                        && self.declarations.add_opaque_call_map(&mut self.model, map)
                    {
                        self.pass.has_changes = true;
                    }
                }
                Type::List(item) => types.push(item),
                Type::Map { key, value } => types.extend([key, value]),
                Type::Union(_) => types.extend(self.types.variants(ty)),
                _ => {}
            }
        }
    }
}
