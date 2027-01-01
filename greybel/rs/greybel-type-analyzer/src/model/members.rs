use greybel_core::Span;

use super::{Dependency, DocumentIndex, KeyRef, MapId, MapOrigin, SemanticModel, SlotId, SlotList};
use crate::types::TypeTable;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MemberLinkTarget {
    pub member: SlotId,
    /// The `type` member's slot.
    pub declaration: SlotId,
}

impl SemanticModel {
    pub(crate) fn is_custom_type_map(&self, map: MapId) -> bool {
        matches!(
            self.map(map).origin,
            MapOrigin::Custom { .. } | MapOrigin::GenericInstance(_) | MapOrigin::NestedKey { .. }
        )
    }

    pub(crate) fn custom_type_name(&self, map: MapId) -> Option<&str> {
        let mut map = map;

        loop {
            map = match self.map(map).origin {
                MapOrigin::GenericInstance(id) => self.generic_instance(id).generic,
                MapOrigin::NestedKey { owner, .. } => owner,
                _ => return self.custom_type_of(map).map(|ty| ty.name.as_str()),
            };
        }
    }

    /// `visible_entry_slots` plus instance-map slots of classes in `map`'s `isa` chain.
    pub(crate) fn member_slots(&self, types: &TypeTable, map: MapId, key: KeyRef<'_>) -> SlotList {
        let mut slots = self.visible_entry_slots(types, map, key);

        for class in self.isa_chain(types, map) {
            let Some(instances) = self.map_of(MapOrigin::Instance(class)) else {
                self.add_read(|| Dependency::Class(class));

                continue;
            };
            let instance_slot = self.own_entry(instances, key);

            if let Some(slot) = instance_slot {
                slots.add(slot);
            }
        }

        slots
    }

    pub(crate) fn add_member_declaration(
        &mut self,
        slot: SlotId,
        document: DocumentIndex,
        span: Span,
    ) {
        let declarations = self.member_declarations.get_or_default(slot);

        if !declarations.contains(&(document, span)) {
            declarations.push((document, span));
        }
    }

    /// Name spans where a `type` block or comment declares `slot`.
    pub(crate) fn member_declarations(&self, slot: SlotId) -> &[(DocumentIndex, Span)] {
        self.member_declarations
            .get(&slot)
            .map_or(&[], Vec::as_slice)
    }

    pub(crate) fn member_declaration_at(
        &self,
        document: DocumentIndex,
        offset: u32,
    ) -> Option<(SlotId, Span)> {
        self.member_declarations
            .iter()
            .find_map(|(&slot, declarations)| {
                let &(_, span) = declarations.iter().find(|&&(candidate, span)| {
                    candidate == document && span.start <= offset && offset <= span.end
                })?;

                Some((slot, span))
            })
    }

    pub(crate) fn add_member_link(&mut self, member: SlotId, declaration: SlotId) {
        for (slot, linked_slot) in [(member, declaration), (declaration, member)] {
            self.member_links
                .get_or_default(slot)
                .push(MemberLinkTarget {
                    member: linked_slot,
                    declaration,
                });
        }
    }

    pub(crate) fn member_links(&self, slot: SlotId) -> &[MemberLinkTarget] {
        self.member_links.get(&slot).map_or(&[], Vec::as_slice)
    }
}
