use std::cell::OnceCell;

use greybel_core::syntax::Call;
use greybel_core::{Ast, BinaryOp, LiteralValue, NodeId, NodeKind, UnaryOp};
use rustc_hash::FxHashSet;

use crate::analysis::Analysis;
use crate::analyzer::Analyzer;
use crate::member_access::MemberAccess;
use crate::model::{DocumentIndex, FunctionData, KeyRef, Parameter, Site, SlotId};
use crate::types::{FunctionRef, Type, TypeId};

/// The parameters with the default null and no annotation that may have a member with one of the names: only null is
/// known of them, and nothing after a check for null, as a caller passes the rest.
pub(super) struct OpenParameters<'a> {
    analyzer: Analyzer<'a>,
    analysis: &'a Analysis,
    names: &'a FxHashSet<&'a str>,
    is_method: bool,
    slots: OnceCell<FxHashSet<SlotId>>,
}

impl<'a> OpenParameters<'a> {
    pub(super) fn new(
        analyzer: Analyzer<'a>,
        analysis: &'a Analysis,
        names: &'a FxHashSet<&'a str>,
        is_method: bool,
    ) -> Self {
        Self {
            analyzer,
            analysis,
            names,
            is_method,
            slots: OnceCell::new(),
        }
    }

    /// Whether `node` of the type `ty` reads one of the parameters, outside of a branch for null.
    pub(super) fn is_read_by(
        &self,
        document: DocumentIndex,
        ast: &Ast,
        node: NodeId,
        ty: TypeId,
    ) -> bool {
        let node = MemberAccess::strip_parentheses(ast, node);

        self.is_null(ty)
            && matches!(ast.kind(node), NodeKind::Identifier(_))
            && self
                .slots_of(document, node)
                .iter()
                .any(|slot| self.slots.get_or_init(|| self.find_slots()).contains(slot))
            && !self.is_in_null_branch(document, ast, node)
    }

    fn find_slots(&self) -> FxHashSet<SlotId> {
        let model = self.analysis.model();
        let mut slots: FxHashSet<SlotId> = model
            .functions()
            .flat_map(|function| {
                let data = model.function(function);

                data.parameters
                    .iter()
                    .filter(|parameter| self.is_candidate(data, parameter))
                    .map(|parameter| parameter.slot)
            })
            .collect();

        if slots.is_empty() {
            return slots;
        }

        let db = self.analyzer.workspace().db();
        let mut matching: FxHashSet<SlotId> = FxHashSet::default();
        let mut other: FxHashSet<SlotId> = FxHashSet::default();

        for (index, file) in self.analysis.documents().iter().enumerate() {
            let (Ok(document), Some(ast)) = (DocumentIndex::try_from(index), file.parse(db).ast())
            else {
                continue;
            };

            for (_, node) in ast.nodes().iter() {
                match &node.kind {
                    NodeKind::Call(call) => {
                        self.add_arguments(document, ast, call, &mut matching, &mut other);
                    }
                    // Who calls a function that is passed on is unknown.
                    NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => {
                        for data in self.functions(document, unary.argument) {
                            matching.extend(data.parameters.iter().map(|parameter| parameter.slot));
                        }
                    }
                    _ => {}
                }
            }
        }

        slots.retain(|slot| matching.contains(slot) || !other.contains(slot));

        slots
    }

    fn is_candidate(&self, function: &FunctionData, parameter: &Parameter) -> bool {
        parameter.default.is_some()
            && self.is_null(self.analysis.model().slot_type(parameter.slot))
            && function
                .doc
                .as_ref()
                .and_then(|doc| doc.param(&parameter.name))
                .is_none_or(|param| param.ty.is_none())
    }

    fn add_arguments(
        &self,
        document: DocumentIndex,
        ast: &Ast,
        call: &Call,
        matching: &mut FxHashSet<SlotId>,
        other: &mut FxHashSet<SlotId>,
    ) {
        let arguments = ast.list(call.arguments);

        if arguments.is_empty() {
            return;
        }

        let is_method = matches!(
            ast.kind(call.base),
            NodeKind::Member(_) | NodeKind::Index(_)
        );

        for data in self.functions(document, call.base) {
            for (parameter, &argument) in data.parameters(is_method).iter().zip(arguments) {
                let Some(ty) = self.analysis.node_type(document, argument) else {
                    continue;
                };

                if self.may_have_member(ty) {
                    matching.insert(parameter.slot);
                } else if !self.is_null(ty) {
                    other.insert(parameter.slot);
                }
            }
        }
    }

    fn may_have_member(&self, ty: TypeId) -> bool {
        let (model, types) = (self.analysis.model(), self.analysis.types());

        Analyzer::can_contain_member(self.analysis, ty, self.is_method)
            || types
                .variants(ty)
                .any(|variant| matches!(types.get(variant), Type::Function(_)))
            || types.object_maps(ty).any(|map| {
                self.names.iter().any(|name| {
                    !model
                        .member_slots(types, map, KeyRef::String(name))
                        .is_empty()
                })
            })
    }

    /// Whether `node` stands in the body of `if name == null`, where it is null whatever the caller passes.
    fn is_in_null_branch(&self, document: DocumentIndex, ast: &Ast, node: NodeId) -> bool {
        let slots = self.slots_of(document, node);
        let is_same = |node: NodeId| {
            self.slots_of(document, node)
                .iter()
                .any(|slot| slots.contains(slot))
        };
        let is_nil = |node: NodeId| matches!(ast.kind(node), NodeKind::Literal(literal) if literal.value == LiteralValue::Nil);
        let path = ast.path_at(ast.span(node).start);

        path.windows(2).any(|nodes| {
            let NodeKind::IfClause(clause) = ast.kind(nodes[0]) else {
                return false;
            };
            let condition = MemberAccess::strip_parentheses(ast, clause.condition);
            let NodeKind::Binary(check) = ast.kind(condition) else {
                return false;
            };

            nodes[1] != clause.condition
                && check.operator == BinaryOp::Equal
                && (is_same(check.left) && is_nil(check.right)
                    || is_nil(check.left) && is_same(check.right))
        })
    }

    fn functions(
        &self,
        document: DocumentIndex,
        node: NodeId,
    ) -> impl Iterator<Item = &'a FunctionData> + use<'a> {
        let analysis = self.analysis;

        analysis
            .node_type(document, node)
            .into_iter()
            .flat_map(|ty| analysis.types().function_refs(ty))
            .filter_map(|function| match function {
                FunctionRef::Body(id) => Some(analysis.model().function(id)),
                _ => None,
            })
    }

    fn slots_of(&self, document: DocumentIndex, node: NodeId) -> &'a [SlotId] {
        self.analysis.references().slots(Site { document, node })
    }

    fn is_null(&self, ty: TypeId) -> bool {
        self.analysis
            .types()
            .variants(ty)
            .all(|variant| variant == TypeId::NULL || variant == TypeId::NEVER)
    }
}
