use greybel_core::{Ast, NodeId, NodeKind, UnaryOp};
use greybel_documents::SourceFile;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::ide::Context;
use crate::model::{DocumentIndex, Site, SlotId};

/// How references cross between an exported name and its `#import {name}` and `#import name` bindings.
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

/// A local name tied to a `module.exports` entry by `export` or by a named import, or to the variable that the imported
/// file assigns to `module.exports`.
#[derive(Debug)]
struct Link {
    kind: LinkKind,
    /// The file of `entry`: another one than that of `local` for `#import name`.
    target: SourceFile,
    entry: Vec<NodeId>,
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

struct FileLinks {
    links: Vec<Link>,
    /// The keys and values of `module.exports = {...}`.
    export_entries: Vec<[NodeId; 2]>,
}

/// The links of files between their names and those of other files. They come from the syntax alone, so one table serves
/// every program of a request.
pub(super) struct LinkTable<'w> {
    analyzer: Analyzer<'w>,
    files: FxHashMap<SourceFile, FileLinks>,
}

impl<'w> LinkTable<'w> {
    pub(super) fn new(analyzer: Analyzer<'w>) -> Self {
        Self {
            analyzer,
            files: FxHashMap::default(),
        }
    }

    pub(super) fn link_slots(
        &mut self,
        analysis: &Analysis,
        mut slots: Vec<SlotId>,
        flow: ImportFlow,
    ) -> Vec<SlotId> {
        let indexes: FxHashMap<SourceFile, DocumentIndex> =
            analysis.documents().iter().copied().zip(0..).collect();

        for &file in analysis.documents() {
            if !self.files.contains_key(&file) {
                self.files.insert(file, self.find_links(file));
            }
        }

        let documents: Vec<(DocumentIndex, &FileLinks)> = analysis
            .documents()
            .iter()
            .map(|file| (indexes[file], &self.files[file]))
            .collect();
        let references = analysis.references();
        let mut known_slots: FxHashSet<SlotId> = slots.iter().copied().collect();

        loop {
            let count = slots.len();

            for &(document, links) in &documents {
                for link in &links.links {
                    let Some(&target) = indexes.get(&link.target) else {
                        continue;
                    };
                    let entry = link.entry.iter().flat_map(|&node| {
                        references
                            .slots(Site {
                                document: target,
                                node,
                            })
                            .iter()
                            .copied()
                    });
                    let local = references.slots(Site {
                        document,
                        node: link.local,
                    });
                    let (is_into_local, is_into_entry) = link.directions(flow);

                    if is_into_local && entry.clone().any(|slot| known_slots.contains(&slot)) {
                        extend(&mut slots, &mut known_slots, local.iter().copied());
                    }

                    if is_into_entry && local.iter().any(|slot| known_slots.contains(slot)) {
                        extend(&mut slots, &mut known_slots, entry);
                    }
                }
            }

            for &(document, links) in &documents {
                let entry_slots = |node| references.slots(Site { document, node });
                let entries: Vec<[NodeId; 2]> = links
                    .export_entries
                    .iter()
                    .copied()
                    .filter(|entry| {
                        entry.iter().any(|&node| {
                            entry_slots(node).iter().any(|it| known_slots.contains(it))
                        })
                    })
                    .collect();

                for node in entries.into_iter().flatten() {
                    extend(
                        &mut slots,
                        &mut known_slots,
                        entry_slots(node).iter().copied(),
                    );
                }
            }

            if slots.len() == count {
                return slots;
            }
        }
    }

    fn find_links(&self, file: SourceFile) -> FileLinks {
        let Some(ast) = file.parse(self.analyzer.workspace().db()).ast() else {
            return FileLinks {
                links: Vec::new(),
                export_entries: Vec::new(),
            };
        };

        FileLinks {
            links: Self::exports(ast, file)
                .chain(Self::bindings(ast, file))
                .chain(self.module_links(ast, file))
                .collect(),
            export_entries: Context::export_map_entries(ast).collect(),
        }
    }

    fn exports(ast: &Ast, file: SourceFile) -> impl Iterator<Item = Link> + '_ {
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
                kind: LinkKind::Export,
                target: file,
                entry: vec![exports_assignment.variable, member.identifier],
                local,
            })
        })
    }

    fn bindings(ast: &Ast, file: SourceFile) -> impl Iterator<Item = Link> + '_ {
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
                        kind: LinkKind::Binding {
                            is_shorthand: key == ast.span(assignment.variable),
                        },
                        target: file,
                        entry: vec![unary.argument, member.identifier],
                        local: assignment.variable,
                    })
                })
            })
    }

    /// `#import name` with the variable of `module.exports = variable` in the file that it names.
    fn module_links<'a>(
        &'a self,
        ast: &'a Ast,
        file: SourceFile,
    ) -> impl Iterator<Item = Link> + 'a {
        let db = self.analyzer.workspace().db();

        file.imports(db).dependencies().filter_map(move |import| {
            let NodeKind::Import(node) = ast.kind(import.node) else {
                return None;
            };

            if ast.span(node.name).is_empty() {
                return None;
            }

            let target = *file.links(db).get(&import.target)?;
            let target_ast = target.parse(db).ast()?;
            let variable = Self::exported_variable(target_ast)?;

            Some(Link {
                kind: LinkKind::Binding {
                    is_shorthand: ast.name(node.name) == target_ast.name(variable),
                },
                target,
                entry: vec![variable],
                local: node.name,
            })
        })
    }

    /// The variable of the last `module.exports = variable` or `= @variable`, unless a later assignment replaces it with
    /// another value.
    fn exported_variable(ast: &Ast) -> Option<NodeId> {
        ast.body()
            .iter()
            .rev()
            .find_map(|&statement| Analyzer::exports_value(ast, statement))
            .map(|value| match ast.kind(value) {
                NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => unary.argument,
                _ => value,
            })
            .filter(|&value| matches!(ast.kind(value), NodeKind::Identifier(_)))
    }
}

impl Analyzer<'_> {
    /// The variable in the statement `module.exports = variable`.
    pub(crate) fn exports_variable(ast: &Ast, statement: NodeId) -> Option<NodeId> {
        Self::exports_value(ast, statement)
            .filter(|&value| matches!(ast.kind(value), NodeKind::Identifier(_)))
    }

    fn exports_value(ast: &Ast, statement: NodeId) -> Option<NodeId> {
        let NodeKind::Assignment(assignment) = ast.kind(statement) else {
            return None;
        };
        let NodeKind::Member(member) = ast.kind(assignment.variable) else {
            return None;
        };
        let is_exports = ast.name(member.base) == Some("module")
            && ast.name(member.identifier) == Some("exports");

        is_exports.then_some(assignment.init)
    }
}

fn extend(
    slots: &mut Vec<SlotId>,
    known_slots: &mut FxHashSet<SlotId>,
    more: impl Iterator<Item = SlotId>,
) {
    slots.extend(more.filter(|&slot| known_slots.insert(slot)));
}
