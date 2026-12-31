use greybel_core::{Ast, NodeId, NodeKind, UnaryOp};

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::ide::Context;
use crate::model::{DocumentIndex, Site, SlotId};

/// How references cross between an exported name and its `#import {name}` bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImportFlow {
    /// Every binding in both directions: all references of one value.
    Value,
    /// From the export into the bindings that repeat its name: what renaming the export changes.
    Name,
}

#[derive(Debug, Clone, Copy)]
enum LinkKind {
    Export,
    Binding { is_shorthand: bool },
}

/// A local name tied to a `module.exports` entry by `export` or by a named import.
#[derive(Debug)]
struct Link {
    document: DocumentIndex,
    kind: LinkKind,
    entry: [NodeId; 2],
    local: NodeId,
}

impl Link {
    fn directions(&self, flow: ImportFlow) -> (bool, bool) {
        match (self.kind, flow) {
            (LinkKind::Export, _) | (LinkKind::Binding { .. }, ImportFlow::Value) => (true, true),
            (LinkKind::Binding { is_shorthand }, ImportFlow::Name) => (is_shorthand, false),
        }
    }
}

impl Analyzer<'_> {
    pub(crate) fn link_slots(
        self,
        analysis: &Analysis,
        mut slots: Vec<SlotId>,
        flow: ImportFlow,
    ) -> Vec<SlotId> {
        let db = self.workspace().db();
        let asts: Vec<(DocumentIndex, &Ast)> = analysis
            .documents()
            .iter()
            .enumerate()
            .filter_map(|(index, file)| {
                Some((
                    DocumentIndex::try_from(index).ok()?,
                    &**file.parse(db).ast()?,
                ))
            })
            .collect();
        let links: Vec<Link> = asts
            .iter()
            .flat_map(|&(document, ast)| {
                Self::exports(ast, document).chain(Self::bindings(ast, document))
            })
            .collect();
        let references = analysis.references();

        loop {
            let count = slots.len();

            for link in &links {
                let site = |node| Site {
                    document: link.document,
                    node,
                };
                let entry: Vec<SlotId> = link
                    .entry
                    .iter()
                    .flat_map(|&node| references.slots(site(node)).iter().copied())
                    .collect();
                let local = references.slots(site(link.local));
                let (is_into_local, is_into_entry) = link.directions(flow);

                if is_into_local && entry.iter().any(|slot| slots.contains(slot)) {
                    extend(&mut slots, local);
                }

                if is_into_entry && local.iter().any(|slot| slots.contains(slot)) {
                    extend(&mut slots, &entry);
                }
            }

            for &(document, ast) in &asts {
                for node in Context::find_export_map_entries(ast, analysis, document, &slots) {
                    extend(&mut slots, references.slots(Site { document, node }));
                }
            }

            if slots.len() == count {
                return slots;
            }
        }
    }

    fn exports(ast: &Ast, document: DocumentIndex) -> impl Iterator<Item = Link> + '_ {
        ast.body().iter().filter_map(move |&statement| {
            let (local, statements) = match ast.kind(statement) {
                NodeKind::Export(export) => {
                    let NodeKind::Assignment(assignment) = ast.kind(export.assignment) else {
                        return None;
                    };

                    (assignment.variable, export.statements)
                }
                NodeKind::Class(class) if class.has_export => (class.name, class.statements),
                _ => return None,
            };
            let &exports_assignment = ast.list(statements).last()?;
            let NodeKind::Assignment(exports_assignment) = ast.kind(exports_assignment) else {
                return None;
            };
            let NodeKind::Member(member) = ast.kind(exports_assignment.variable) else {
                return None;
            };

            Some(Link {
                document,
                kind: LinkKind::Export,
                entry: [exports_assignment.variable, member.identifier],
                local,
            })
        })
    }

    fn bindings(ast: &Ast, document: DocumentIndex) -> impl Iterator<Item = Link> + '_ {
        ast.nodes()
            .iter()
            .filter_map(|(id, node)| match &node.kind {
                NodeKind::Import(import) => Some((id, import.name)),
                _ => None,
            })
            .flat_map(move |(import, module)| {
                ast.descendants(import).filter_map(move |node| {
                    let NodeKind::Assignment(assignment) = ast.kind(node) else {
                        return None;
                    };
                    let NodeKind::Unary(unary) = ast.kind(assignment.init) else {
                        return None;
                    };
                    let NodeKind::Member(member) = ast.kind(unary.argument) else {
                        return None;
                    };
                    let is_module = ast.name(member.base) == ast.name(module);
                    let key = ast.span(member.identifier);

                    (unary.operator == UnaryOp::AddressOf && is_module).then(|| Link {
                        document,
                        kind: LinkKind::Binding {
                            is_shorthand: key == ast.span(assignment.variable),
                        },
                        entry: [unary.argument, member.identifier],
                        local: assignment.variable,
                    })
                })
            })
    }
}

fn extend(slots: &mut Vec<SlotId>, more: &[SlotId]) {
    for &slot in more {
        if !slots.contains(&slot) {
            slots.push(slot);
        }
    }
}
