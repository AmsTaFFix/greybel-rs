mod annotation;
mod class;
mod condition;
mod declaration;
mod deprecation;
mod implicit;
mod inheritance;
mod literal;
mod member;
mod operation;
mod type_test;

use greybel_core::ast::{NodeFieldContainer, NodeList};
use greybel_core::{Ast, NodeId, NodeKind};
use greybel_symbols::Keyword;
use greybel_symbols::annotations::{TAG_PREFIX, Tag};
use greybel_symbols::names::SELF;
use rustc_hash::{FxHashMap, FxHashSet};

pub(crate) use self::class::ClassTable;
pub(crate) use self::literal::LiteralTable;
pub(crate) use self::operation::{Evaluation, Operand};
use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::infer::Inference;
use crate::infer::generic::Evidence;
use crate::infer::pass::Unit;
use crate::model::{DocumentIndex, MapId, MapOrigin, ScopeId, SignatureType, Site};
use crate::types::{FunctionRef, LiteralType, Type, TypeId, TypeNotation};

/// Whether a declared type is accepted where another one is expected.
pub(super) type AcceptanceTable = FxHashMap<(MapId, MapId), bool>;

#[derive(Clone)]
pub(crate) struct DeferredDiagnostic {
    document: DocumentIndex,
    unit: Unit,
    kind: DiagnosticKind,
    node: NodeId,
    message: Vec<MessagePart>,
}

#[derive(Clone)]
pub(super) enum MessagePart {
    Text(String),
    Type(TypeId),
}

impl DeferredDiagnostic {
    pub(crate) fn document(&self) -> DocumentIndex {
        self.document
    }

    pub(crate) fn unit(&self) -> Unit {
        self.unit
    }

    pub(crate) fn render(&self, notation: TypeNotation<'_>, ast: &Ast) -> Diagnostic {
        let message = self
            .message
            .iter()
            .map(|part| match part {
                MessagePart::Text(text) => text.clone(),
                MessagePart::Type(ty) => notation.display(*ty).to_string(),
            })
            .collect();

        Diagnostic::new(self.kind, ast.lines(), ast.span(self.node), message)
    }
}

impl Inference<'_> {
    pub(super) fn defer_diagnostic(
        &mut self,
        kind: DiagnosticKind,
        node: NodeId,
        message: Vec<MessagePart>,
    ) {
        if self.position.context.current.is_none() {
            self.pass
                .findings
                .deferred_diagnostics
                .push(DeferredDiagnostic {
                    document: self.position.document,
                    unit: self.position.unit,
                    kind,
                    node,
                    message,
                });
        }
    }

    pub(super) fn is_assignable(&self, actual: TypeId, target: TypeId) -> bool {
        self.types.variants(actual).any(|actual| {
            self.types
                .variants(target)
                .any(|target| self.is_variant_assignable(actual, target))
        })
    }

    fn is_variant_assignable(&self, actual: TypeId, target: TypeId) -> bool {
        let lenient =
            |ty: &Type| matches!(ty, Type::Any | Type::Unknown | Type::TypeParameter { .. });
        let (actual, target) = (self.types.get(actual), self.types.get(target));

        if lenient(actual) || lenient(target) || matches!(actual, Type::Null | Type::Never) {
            return true;
        }

        match (actual, target) {
            (Type::Class(actual), Type::Class(target)) => self.program.api.inherits(actual, target),
            (Type::Literal(actual), Type::Literal(target)) => actual == target,
            (
                Type::Literal(LiteralType::Number(_)) | Type::Number,
                Type::Literal(LiteralType::Number(_)) | Type::Number,
            )
            | (
                Type::Literal(LiteralType::String(_)) | Type::String,
                Type::Literal(LiteralType::String(_)) | Type::String,
            )
            | (
                Type::Map { .. } | Type::Object(_) | Type::Class(_),
                Type::Map { .. } | Type::Object(_) | Type::Class(_),
            )
            | (Type::List(_), Type::List(_))
            | (Type::Function(_), Type::Function(_)) => true,
            _ => false,
        }
    }

    /// Like `is_assignable`, but a declared type must also extend the other one or have its members.
    fn is_argument_accepted(&self, actual: TypeId, parameter: TypeId) -> bool {
        self.is_accepted(actual, parameter, &mut AcceptanceTable::default())
    }

    pub(super) fn is_accepted(
        &self,
        actual: TypeId,
        target: TypeId,
        results: &mut AcceptanceTable,
    ) -> bool {
        self.types.variants(actual).any(|actual| {
            self.types.variants(target).any(|target| {
                self.is_variant_assignable(actual, target)
                    && self.is_declared_type_accepted(actual, target, results)
            })
        })
    }

    fn is_declared_type_accepted(
        &self,
        actual: TypeId,
        target: TypeId,
        results: &mut AcceptanceTable,
    ) -> bool {
        let (Some(actual), Some(target)) = (self.declared_map(actual), self.declared_map(target))
        else {
            return true;
        };

        if let Some(&result) = results.get(&(actual, target)) {
            return result;
        }

        // Types whose members lead back to them are accepted if nothing else speaks against it.
        results.insert((actual, target), true);

        let lineage = self.declared_lineage(actual);
        let result = lineage
            .iter()
            .any(|&map| self.generic_map(map) == self.generic_map(target))
            || lineage.iter().any(|&map| self.has_unknown_parent(map))
            || self.has_required_members(&lineage, target, results);

        results.insert((actual, target), result);

        result
    }

    /// `map` with the types that it extends. A type parameter stands for its bound: with `@template T extends Command`,
    /// a `Wrapper<T>` that extends `T` also extends `Command`.
    fn declared_lineage(&self, map: MapId) -> Vec<MapId> {
        let mut lineage = Vec::new();
        let mut stack = vec![map];

        while let Some(map) = stack.pop() {
            for map in self.model.isa_chain(&self.types, map) {
                if lineage.contains(&map) {
                    continue;
                }

                lineage.push(map);
                stack.extend(
                    self.type_parameter_parents(map)
                        .flat_map(|bound| self.types.object_maps(bound)),
                );
            }
        }

        lineage
    }

    /// The bounds of the type parameters that `map` extends.
    fn type_parameter_parents(&self, map: MapId) -> impl Iterator<Item = TypeId> + '_ {
        self.types
            .variants(self.model.slot_type(self.model.map(map).isa))
            .filter_map(|parent| match self.types.get(parent) {
                Type::TypeParameter { bound, .. } => Some(*bound),
                _ => None,
            })
    }

    /// The map of a declared type or of an instance of one, as `new Output`.
    fn declared_map(&self, ty: TypeId) -> Option<MapId> {
        let map = self.types.object_map(ty)?;
        let is_declared = |map: MapId| {
            matches!(
                self.model.map(self.generic_map(map)).origin,
                MapOrigin::Custom { .. }
            )
        };
        let is_instance = || {
            let data = self.model.map(map);

            // A computed key may add any member.
            matches!(data.origin, MapOrigin::New(_))
                && data.dynamic_write.is_none()
                && self
                    .model
                    .isa_chain(&self.types, map)
                    .into_iter()
                    .any(is_declared)
        };

        (is_declared(map) || is_instance()).then_some(map)
    }

    fn generic_map(&self, map: MapId) -> MapId {
        match self.model.map(map).origin {
            MapOrigin::GenericInstance(id) => self.model.generic_instance(id).generic,
            _ => map,
        }
    }

    fn has_unknown_parent(&self, map: MapId) -> bool {
        self.model
            .known_slot_type(self.model.map(map).isa)
            .is_some_and(|isa| {
                self.types
                    .variants(isa)
                    .any(|parent| matches!(self.types.get(parent), Type::Any | Type::Unknown))
            })
            || self
                .type_parameter_parents(map)
                .any(|bound| self.types.object_maps(bound).next().is_none())
    }

    fn is_never_callable(&self, ty: TypeId) -> bool {
        self.types.variants(ty).all(|variant| {
            !matches!(
                self.types.get(variant),
                Type::Function(_) | Type::Any | Type::Unknown | Type::TypeParameter { .. }
            )
        })
    }

    pub(crate) fn validate_call(
        &mut self,
        node: NodeId,
        callee: TypeId,
        arguments: &[TypeId],
        argument_nodes: NodeList,
        method: bool,
    ) {
        if callee == TypeId::UNKNOWN {
            return;
        }

        if !arguments.is_empty() && self.is_never_callable(callee) {
            self.defer_diagnostic(
                DiagnosticKind::CallOfNonCallable,
                node,
                vec![
                    MessagePart::Text("Cannot call a value of type ".into()),
                    MessagePart::Type(callee),
                    MessagePart::Text(".".into()),
                ],
            );

            return;
        }

        let mut max_parameters = None;
        let mut single_function = None;

        for (index, variant) in self.types.variants(callee).enumerate() {
            let Type::Function(function) = *self.types.get(variant) else {
                return;
            };
            let Some(count) = self.model.parameter_count(function, method) else {
                return;
            };

            max_parameters = max_parameters.max(Some(count));
            single_function = (index == 0).then_some(function);
        }

        if let Some(max_parameters) =
            max_parameters.filter(|&max_parameters| arguments.len() > max_parameters)
        {
            self.report(
                DiagnosticKind::CallArityMismatch,
                node,
                format!(
                    "Expected at most {max_parameters} arguments but got {}.",
                    arguments.len()
                ),
            );

            return;
        }

        if let Some(function) = single_function {
            self.validate_arguments(node, function, arguments, argument_nodes, method);
        }
    }

    fn validate_arguments(
        &mut self,
        node: NodeId,
        function: FunctionRef,
        arguments: &[TypeId],
        argument_nodes: NodeList,
        method: bool,
    ) {
        let Some(signature) = self.model.signature(function, method) else {
            return;
        };
        let parameter_types: Vec<Option<TypeId>> = signature
            .parameters
            .iter()
            .map(|parameter| match parameter.ty {
                SignatureType::Value(ty) if parameter.has_annotation && parameter.optional => {
                    Some(self.types.union_all([ty, TypeId::NULL]))
                }
                SignatureType::Value(ty) if parameter.has_annotation => Some(ty),
                _ => None,
            })
            .collect();

        self.validate_bounds(node, &parameter_types, arguments);
        for (index, (&parameter_type, &actual)) in parameter_types.iter().zip(arguments).enumerate()
        {
            let Some(parameter_type) = parameter_type else {
                continue;
            };
            let has_literals = self
                .types
                .variants(parameter_type)
                .any(|variant| matches!(self.types.get(variant), Type::Literal(_)));
            let literal = has_literals
                .then(|| self.ast().list(argument_nodes).get(index).copied())
                .flatten()
                .and_then(|argument| self.literal_type_of(argument));
            let actual = literal.unwrap_or(actual);

            if !self.is_argument_accepted(actual, parameter_type) {
                self.defer_diagnostic(
                    DiagnosticKind::CallSignatureMismatch,
                    node,
                    vec![
                        MessagePart::Text(format!("Argument {} expects ", index + 1)),
                        MessagePart::Type(parameter_type),
                        MessagePart::Text(" but got ".into()),
                        MessagePart::Type(actual),
                        MessagePart::Text(".".into()),
                    ],
                );
            }
        }
    }

    fn validate_bounds(
        &mut self,
        node: NodeId,
        parameter_types: &[Option<TypeId>],
        arguments: &[TypeId],
    ) {
        let mut evidence = Evidence::default();
        let mut bounds = Vec::new();

        for (&parameter_type, &actual) in parameter_types.iter().zip(arguments) {
            let Some(parameter_type) = parameter_type else {
                continue;
            };

            self.bind(parameter_type, actual, &mut evidence);
            self.type_parameter_bounds(parameter_type, &mut bounds);
        }

        for (name, bound) in bounds {
            if bound == TypeId::ANY || bound == TypeId::UNKNOWN {
                continue;
            }

            let Some(types) = evidence.get(&name).cloned() else {
                continue;
            };
            let actual = self.types.union_all(types);

            if !self.is_assignable(actual, bound) {
                self.defer_diagnostic(
                    DiagnosticKind::TypeMismatch,
                    node,
                    vec![
                        MessagePart::Text("Type argument ".into()),
                        MessagePart::Type(actual),
                        MessagePart::Text(" does not satisfy constraint ".into()),
                        MessagePart::Type(bound),
                        MessagePart::Text(format!(" for \"{name}\".")),
                    ],
                );
            }
        }
    }

    pub(crate) fn validate_index(&mut self, node: NodeId, base: TypeId) {
        let indexable = self.types.variants(base).any(|variant| {
            !matches!(
                self.types.get(variant),
                Type::Number
                    | Type::Literal(LiteralType::Number(_))
                    | Type::Function(_)
                    | Type::Null
            )
        });

        if !indexable && base != TypeId::UNKNOWN {
            self.defer_diagnostic(
                DiagnosticKind::IndexOfNonIndexable,
                node,
                vec![
                    MessagePart::Text("Cannot index a value of type ".into()),
                    MessagePart::Type(base),
                    MessagePart::Text(".".into()),
                ],
            );
        }
    }

    pub(crate) fn validate_against_annotation(
        &mut self,
        node: NodeId,
        tag: Tag,
        name: &str,
        annotation_type: TypeId,
        inferred_type: TypeId,
    ) {
        if !self.is_assignable(inferred_type, annotation_type) {
            self.defer_diagnostic(
                DiagnosticKind::AnnotationSignatureMismatch,
                node,
                vec![
                    MessagePart::Text(format!("{TAG_PREFIX}{tag} \"{name}\" expects ")),
                    MessagePart::Type(annotation_type),
                    MessagePart::Text(" but is inferred as ".into()),
                    MessagePart::Type(inferred_type),
                    MessagePart::Text(".".into()),
                ],
            );
        }
    }

    pub(crate) fn validate_declared_type(
        &mut self,
        variable: NodeId,
        declaration_type: TypeId,
        value: TypeId,
    ) {
        let ast = self.ast();

        if ast.type_syntax.variable(variable).is_none()
            || self.is_assignable(value, declaration_type)
        {
            return;
        }

        let name = ast.text(variable).unwrap_or_default().to_owned();

        self.defer_diagnostic(
            DiagnosticKind::AnnotationSignatureMismatch,
            variable,
            vec![
                MessagePart::Text(format!("\"{name}\" is declared as ")),
                MessagePart::Type(declaration_type),
                MessagePart::Text(" but is assigned ".into()),
                MessagePart::Type(value),
                MessagePart::Text(".".into()),
            ],
        );
    }

    pub(crate) fn function_name(&self, function: NodeId) -> String {
        let ast = self.ast();
        let NodeKind::Function(declaration) = ast.kind(function) else {
            return Keyword::Function.as_str().to_owned();
        };

        declaration
            .assignment
            .and_then(|assignment| match ast.kind(assignment) {
                NodeKind::Assignment(assignment) => ast.text(assignment.variable),
                _ => None,
            })
            .unwrap_or(Keyword::Function.as_str())
            .to_owned()
    }

    pub(crate) fn validate_self_assignment(&mut self, target: NodeId, init: NodeId) {
        let (Some(name), Some(read)) = (self.identifier_name(target), self.identifier_name(init))
        else {
            return;
        };

        if name != read
            || !matches!(self.ast().kind(target), NodeKind::Identifier(_))
            || !matches!(self.ast().kind(init), NodeKind::Identifier(_))
        {
            return;
        }

        let Some(name_id) = self.identifier_name_id(target) else {
            return;
        };
        let Some(slot) = self.model.variable_by_id(self.position.scope, name_id) else {
            return;
        };

        if self.resolve_variable(name_id) != Some(slot) {
            return;
        }

        self.report(
            DiagnosticKind::SelfAssignment,
            target,
            format!("\"{name}\" is assigned to itself."),
        );
    }

    pub(crate) fn validate_native_override(&mut self, node: NodeId, name: &str) {
        if self.program.api.is_general_function(name) {
            self.report(
                DiagnosticKind::NativeOverride,
                node,
                format!("Assignment to \"{name}\" replaces the native function of that name."),
            );
        }
    }

    pub(crate) fn validate_variables(&mut self) {
        let read_slots = self.references.read_slots();
        let loop_variables = self.collect_loop_variables();
        let mut unused_diagnostics = Vec::new();

        for id in self.model.functions() {
            let function = self.model.function(id);
            let document = function.site.document;
            let ast = self.program.ast(document);

            if !self.is_checked(document)
                || !matches!(ast.kind(function.site.node), NodeKind::Function(_))
            {
                continue;
            }

            let assignment_names: FxHashSet<&str> = ast
                .kind(function.site.node)
                .as_scope()
                .map(|scope| ast.list(scope.scope().definitions))
                .unwrap_or_default()
                .iter()
                .filter_map(|&definition| match ast.kind(definition) {
                    NodeKind::Assignment(assignment) => match ast.kind(assignment.variable) {
                        NodeKind::Identifier(identifier) => Some(ast.resolve(identifier.name)),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();

            for (name, slot) in self.model.variables(ScopeId::Function(id)) {
                let Some(&first) = self
                    .references
                    .definition_sites(slot)
                    .iter()
                    .find(|site| site.document == document)
                else {
                    continue;
                };
                let parameter = function
                    .parameters
                    .iter()
                    .any(|parameter| parameter.name == name);

                if !parameter && !assignment_names.contains(name) {
                    continue;
                }

                let is_reportable = name != SELF
                    && !name.starts_with('_')
                    && self
                        .model
                        .known_slot_type(slot)
                        .is_none_or(|ty| self.types.function_refs(ty).next().is_none());

                if is_reportable && !read_slots.contains(&slot) {
                    let (kind, label) = if parameter {
                        (DiagnosticKind::UnusedParameter, "Unused parameter")
                    } else {
                        (DiagnosticKind::UnusedLocal, "Unused local")
                    };

                    let message = if parameter {
                        format!(
                            "{label} \"{name}\"; name it \"_{name}\" if callers need the parameter."
                        )
                    } else {
                        format!("{label} \"{name}\".")
                    };

                    unused_diagnostics.push((kind, first, message));
                }

                if !parameter
                    && let Some(outer) =
                        self.find_outer_binding(function.outer_scope, name, &loop_variables)
                {
                    let document = &self.program.document(outer.document);
                    let line = document
                        .ast
                        .lines()
                        .line(document.ast.span(outer.node).start);

                    let kind = if outer.document == first.document {
                        DiagnosticKind::Shadow
                    } else {
                        DiagnosticKind::CrossFileShadow
                    };

                    unused_diagnostics.push((
                        kind,
                        first,
                        format!(
                            "\"{name}\" shadows the variable from {}:{line}.",
                            document.uri.label()
                        ),
                    ));
                }
            }
        }

        for (kind, site, message) in unused_diagnostics {
            self.report_in(site.document, kind, site.node, message);
        }
    }

    /// Ignore `for` loop variables: a function local with the same name is a separate counter.
    fn find_outer_binding(
        &self,
        outer: ScopeId,
        name: &str,
        loop_variables: &FxHashSet<Site>,
    ) -> Option<Site> {
        [outer, ScopeId::Global]
            .into_iter()
            .filter_map(|scope| self.model.variable(scope, name))
            .map(|slot| self.references.definition_sites(slot))
            .filter(|sites| !sites.iter().all(|site| loop_variables.contains(site)))
            .flatten()
            .min_by_key(|site| site.document)
            .copied()
    }

    fn collect_loop_variables(&self) -> FxHashSet<Site> {
        self.checked_documents()
            .into_iter()
            .flat_map(|document| {
                self.program
                    .ast(document)
                    .nodes()
                    .iter()
                    .filter_map(move |(_, node)| match &node.kind {
                        NodeKind::For(for_loop) => Some(Site {
                            document,
                            node: for_loop.variable,
                        }),
                        _ => None,
                    })
            })
            .collect()
    }
}
