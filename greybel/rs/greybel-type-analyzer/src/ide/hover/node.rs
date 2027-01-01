use std::fmt::Write as _;

use greybel_core::{ColumnSettings, NodeId};

use super::{Hover, HoverKind};
use crate::ide::Context;
use crate::model::Site;
use crate::types::TypeId;

impl Context<'_> {
    pub(super) fn hover(&self) -> Option<Hover> {
        let Some((node, ty)) = self
            .ast
            .path_at(self.offset)
            .into_iter()
            .rev()
            .find_map(|node| Some((node, self.analysis.node_type(self.document, node)?)))
        else {
            // Standing on the member's own name in a declared type's `@function`/`@property` block: that name is
            // never a reference node `path_at` can find, so the signature comes from the member's own slot instead.
            return self.declared_member_hover();
        };
        let notation = self
            .analysis
            .notation_in(self.analysis.types())
            .qualify_for_document(self.document);
        let mut text = match self.ast.name(node) {
            Some(name) => format!("{name}: {}", notation.display(ty)),
            None => notation.display(ty).to_string(),
        };

        if let Some(declared_type) = self.declared_type_at_definition(node)
            && declared_type != ty
        {
            let _ = write!(text, " (declared: {})", notation.display(declared_type));
        }

        if let Some(content) = notation.map_content(ty) {
            text.push(' ');
            text.push_str(&content);
        }

        Some(Hover {
            range: self
                .ast
                .lines()
                .range(self.ast.span(node), ColumnSettings::default()),
            text,
            kind: HoverKind::Signature,
            documentation: self.analysis.documentation(ty),
        })
    }

    fn declared_member_hover(&self) -> Option<Hover> {
        let model = self.analysis.model();
        let (slot, span) = model.member_declaration_at(self.document, self.offset)?;
        let ty = model.slot_type(slot);
        let name = self.ast.slice(span);
        let notation = self
            .analysis
            .notation_in(self.analysis.types())
            .qualify_for_document(self.document);
        let text = format!("{name}: {}", notation.display(ty));

        Some(Hover {
            range: self.ast.lines().range(span, ColumnSettings::default()),
            text,
            kind: HoverKind::Signature,
            documentation: self.analysis.documentation(ty),
        })
    }

    fn declared_type_at_definition(&self, node: NodeId) -> Option<TypeId> {
        let site = Site {
            document: self.document,
            node,
        };
        let references = self.analysis.references();
        let &[slot] = references.slots(site) else {
            return None;
        };

        references
            .definition_sites(slot)
            .contains(&site)
            .then(|| self.analysis.model().slot_type(slot))
    }
}
