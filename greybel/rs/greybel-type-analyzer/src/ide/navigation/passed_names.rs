use greybel_core::{Ast, ColumnSettings, LiteralValue, NodeId, NodeKind};
use greybel_documents::SourceFile;
use rustc_hash::FxHashSet;

use super::Location;
use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::member_access::MemberAccess;
use crate::model::{DocumentIndex, KeyRef, Site, SlotId};
use crate::types::FunctionRef;

/// The positions of a map and of a member name among the arguments of a call or the parameters of a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct NamedMember {
    map: usize,
    name: usize,
}

/// Follows a map and a name through the functions that both are passed to.
struct KeyParameterSearch<'a, 'w> {
    analyzer: Analyzer<'w>,
    analysis: &'a Analysis,
    visited_functions: FxHashSet<(Site, NamedMember)>,
}

impl<'w> KeyParameterSearch<'_, 'w> {
    /// Whether the function called at `callee` uses the name as a key of the map. It doesn't if it isn't known.
    fn is_key_in_call(
        &mut self,
        document: DocumentIndex,
        ast: &Ast,
        callee: NodeId,
        arguments: NamedMember,
    ) -> bool {
        let analysis = self.analysis;
        let Some(ty) = analysis.node_type(document, callee) else {
            return false;
        };
        let is_method = matches!(ast.kind(callee), NodeKind::Member(_) | NodeKind::Index(_));

        analysis.types().function_refs(ty).any(|function| {
            let FunctionRef::Body(id) = function else {
                return false;
            };
            let data = analysis.model().function(id);
            let skipped = data.parameters.len() - data.parameters(is_method).len();

            self.is_key_in_function(
                data.site,
                NamedMember {
                    map: arguments.map + skipped,
                    name: arguments.name + skipped,
                },
            )
        })
    }

    fn is_key_in_function(&mut self, function: Site, parameters: NamedMember) -> bool {
        if !self.visited_functions.insert((function, parameters)) {
            return false;
        }

        let model = self.analysis.model();
        let (Some(ast), Some(id)) = (self.ast(function.document), model.function_at(function))
        else {
            return false;
        };
        let slot_of = |index: usize| Some(model.function(id).parameters.get(index)?.slot);
        let (Some(map), Some(name)) = (slot_of(parameters.map), slot_of(parameters.name)) else {
            return false;
        };
        let maps = self.find_aliases(ast, function, map);
        let names = self.find_aliases(ast, function, name);
        let document = function.document;

        ast.descendants(function.node).any(|node| {
            if !matches!(ast.kind(node), NodeKind::Member(_))
                && !Analyzer::is_user_function_call(self.analysis, document, ast, node)
                && let Some(access) = MemberAccess::from_node(ast, node)
                && self.reads(ast, document, access.base, &maps)
                && self.reads(ast, document, access.key, &names)
            {
                return true;
            }

            let NodeKind::Call(call) = ast.kind(node) else {
                return false;
            };
            let arguments = ast.list(call.arguments);
            let find_positions = |slots: &[SlotId]| -> Vec<usize> {
                (0..arguments.len())
                    .filter(|&position| self.reads(ast, document, arguments[position], slots))
                    .collect()
            };
            let (map_positions, name_positions) = (find_positions(&maps), find_positions(&names));

            map_positions.iter().any(|&map| {
                name_positions.iter().any(|&name| {
                    self.is_key_in_call(document, ast, call.base, NamedMember { map, name })
                })
            })
        })
    }

    /// The parameter and the variables that are only set to it. Empty if the parameter itself is set again, as it then
    /// may hold another value.
    fn find_aliases(&self, ast: &Ast, function: Site, parameter: SlotId) -> Vec<SlotId> {
        let references = self.analysis.references();
        let document = function.document;
        let is_set_once = |slot: SlotId| references.definition_sites(slot).len() == 1;

        if !is_set_once(parameter) {
            return Vec::new();
        }

        let mut aliases = vec![parameter];
        let mut count = 0;

        while count < aliases.len() {
            count = aliases.len();

            for node in ast.descendants(function.node) {
                let NodeKind::Assignment(assignment) = ast.kind(node) else {
                    continue;
                };

                if !matches!(ast.kind(assignment.variable), NodeKind::Identifier(_))
                    || !self.reads(ast, document, assignment.init, &aliases)
                {
                    continue;
                }

                let node = assignment.variable;

                for &slot in references.slots(Site { document, node }) {
                    if is_set_once(slot) && !aliases.contains(&slot) {
                        aliases.push(slot);
                    }
                }
            }
        }

        aliases
    }

    fn reads(&self, ast: &Ast, document: DocumentIndex, node: NodeId, slots: &[SlotId]) -> bool {
        let node = MemberAccess::strip_parentheses(ast, node);

        matches!(ast.kind(node), NodeKind::Identifier(_))
            && self
                .analysis
                .references()
                .slots(Site { document, node })
                .iter()
                .any(|slot| slots.contains(slot))
    }

    fn ast(&self, document: DocumentIndex) -> Option<&'w Ast> {
        let file = *self.analysis.documents().get(document as usize)?;

        file.parse(self.analyzer.workspace().db())
            .ast()
            .map(|ast| &**ast)
    }
}

impl Analyzer<'_> {
    /// Member names passed in one call with their map, as in `replace(Log, "read", @fake)`, to a function that uses them
    /// as a key of that map.
    pub(super) fn passed_name_sites(
        self,
        analysis: &Analysis,
        slots: &[SlotId],
        names: &FxHashSet<&str>,
    ) -> Vec<((SourceFile, NodeId), Location)> {
        if names.is_empty() {
            return Vec::new();
        }

        let db = self.workspace().db();
        let (model, types) = (analysis.model(), analysis.types());
        let mut sites = Vec::new();

        for (index, &file) in analysis.documents().iter().enumerate() {
            let (Ok(document), Some(ast)) = (DocumentIndex::try_from(index), file.parse(db).ast())
            else {
                continue;
            };

            for (_, node) in ast.nodes().iter() {
                let NodeKind::Call(call) = &node.kind else {
                    continue;
                };
                let arguments = ast.list(call.arguments);

                for (name_position, &argument) in arguments.iter().enumerate() {
                    let NodeKind::Literal(literal) = ast.kind(argument) else {
                        continue;
                    };
                    let LiteralValue::String(text) = literal.value else {
                        continue;
                    };
                    let name = ast.read(text);

                    if !names.contains(&*name) {
                        continue;
                    }

                    let has_member = |argument: NodeId| {
                        analysis.node_type(document, argument).is_some_and(|ty| {
                            types.object_maps(ty).any(|map| {
                                model
                                    .member_slots(types, map, KeyRef::String(&name))
                                    .iter()
                                    .any(|slot| slots.contains(slot))
                            })
                        })
                    };
                    let is_key = arguments.iter().enumerate().any(|(map, &other)| {
                        has_member(other)
                            && KeyParameterSearch {
                                analyzer: self,
                                analysis,
                                visited_functions: FxHashSet::default(),
                            }
                            .is_key_in_call(
                                document,
                                ast,
                                call.base,
                                NamedMember {
                                    map,
                                    name: name_position,
                                },
                            )
                    });

                    if is_key {
                        sites.push((
                            (file, argument),
                            Location {
                                uri: file.uri(db).clone(),
                                range: ast.lines().range(text.span(), ColumnSettings::default()),
                            },
                        ));
                    }
                }
            }
        }

        sites
    }
}
