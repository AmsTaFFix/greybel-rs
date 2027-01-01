use std::sync::Arc;

use greybel_core::ast::{NodeFieldContainer, Scope};
use greybel_core::{NodeId, NodeKind};
use greybel_documents::{ImportKind, OnceSite};
use greybel_symbols::names::{GLOBALS, LOCALS, MODULE};
use rustc_hash::FxHashSet;

use super::Inference;
use crate::model::{DocumentIndex, FunctionId, Parameter, ScopeId, Site};

impl Inference<'_> {
    pub(super) fn declare(&mut self) {
        let root = self.program.root;
        let mut document_stack = vec![root];
        let mut reachable = FxHashSet::from_iter([root]);

        while let Some(document) = document_stack.pop() {
            let mut dependencies: Vec<_> = self
                .program
                .document(document)
                .dependencies
                .iter()
                .map(|(&node, &(kind, target))| (node, kind, target))
                .collect();

            dependencies.sort_unstable_by_key(|&(node, _, target)| (target, node));
            for (node, kind, target) in dependencies {
                if !kind.runs_code() || target < root || !reachable.insert(target) {
                    continue;
                }

                let site = self.program.once_plan.site(document, node);

                self.program.top_level_scopes[target as usize] = match kind {
                    ImportKind::Import => self.module_scope(target),
                    ImportKind::IncludeOnce | ImportKind::NativeImport
                        if site != Some(&OnceSite::Include) =>
                    {
                        ScopeId::Global
                    }
                    _ => self.program.top_level_scope(document),
                };
                document_stack.push(target);
            }
        }

        self.declare_types();
        self.declare_statement_types();
        for document in self.execution_order() {
            self.position.document = document;
            self.declare_document();
        }

        self.position.document = root;
        self.declare_constants(reachable);
    }

    /// `declare` for modules without a program around them.
    pub(super) fn declare_modules(&mut self) {
        let documents = self.program.own_documents();

        for document in documents.clone() {
            self.program.top_level_scopes[document as usize] = self.module_scope(document);
        }

        self.declare_types();
        self.declare_statement_types();
        for document in documents.clone() {
            self.position.document = document;
            self.declare_document();
        }

        self.position.document = self.program.root;
        self.declare_constants(documents.collect());
    }

    /// Reachable documents in execution order: `SlotId`s then ascend, so `FactList` appends instead of shifting entries.
    fn execution_order(&self) -> Vec<DocumentIndex> {
        let mut order = Vec::new();
        let root = self.program.root;
        let mut visits = FxHashSet::from_iter([root]);
        let mut stack = vec![(root, self.runtime_dependencies(root))];

        while let Some((document, targets)) = stack.last_mut() {
            match targets.next() {
                Some(target) if target >= root && visits.insert(target) => {
                    stack.push((target, self.runtime_dependencies(target)));
                }
                Some(_) => {}
                None => {
                    order.push(*document);
                    stack.pop();
                }
            }
        }

        order
    }

    fn runtime_dependencies(&self, document: DocumentIndex) -> std::vec::IntoIter<DocumentIndex> {
        let ast = self.program.ast(document);
        let mut targets: Vec<_> = self
            .program
            .document(document)
            .dependencies
            .iter()
            .filter(|(_, (kind, _))| kind.runs_code())
            .map(|(&node, &(_, target))| (ast.span(node).start, target))
            .collect();

        targets.sort_unstable();

        targets
            .into_iter()
            .map(|(_, target)| target)
            .collect::<Vec<_>>()
            .into_iter()
    }

    fn declare_document(&mut self) {
        let ast = self.ast();

        for &function in &ast.scopes {
            self.function_id(function);
        }

        let top_level = self.program.top_level_scope(self.position.document);

        self.declare_variables(top_level, ast.root());
    }

    pub(super) fn declare_variables(&mut self, scope: ScopeId, node: NodeId) {
        let ast = self.ast();
        let Some(data) = ast.kind(node).as_scope().map(Scope::scope) else {
            return;
        };

        for &definition in ast.list(data.definitions) {
            let variable = match ast.kind(definition) {
                NodeKind::Assignment(assignment) => assignment.variable,
                NodeKind::For(for_loop) => for_loop.variable,
                _ => continue,
            };

            if matches!(self.identifier_name(variable), Some(GLOBALS | LOCALS)) {
                continue;
            }

            if let Some(name) = self.identifier_name_id(variable) {
                self.model.insert_variable_by_id(scope, name);
            }
        }
    }

    pub(super) fn module_scope(&mut self, document: DocumentIndex) -> ScopeId {
        let site = Site {
            document,
            node: self.program.ast(document).root(),
        };
        let scope = self.model.add_module_scope(site);

        self.model.insert_variable(scope, MODULE);

        scope
    }

    pub(crate) fn function_id(&mut self, node: NodeId) -> FunctionId {
        let site = self.position.site(node);

        if let Some(id) = self
            .model
            .function_in_context(site, self.position.context.current)
        {
            return id;
        }

        let ast = self.ast();
        let NodeKind::Function(function) = ast.kind(node) else {
            unreachable!("functions are function nodes")
        };
        let outer = match ast.node(node).scope {
            Some(scope) if scope != ast.root() => ScopeId::Function(self.function_id(scope)),
            _ => self.program.top_level_scope(self.position.document),
        };
        let id = self
            .model
            .add_function(site, outer, self.position.context.current);
        let scope = ScopeId::Function(id);
        let parameters = ast
            .list(function.parameters)
            .iter()
            .filter_map(|&parameter| {
                let (variable, default) = match ast.kind(parameter) {
                    NodeKind::Assignment(assignment) => (
                        assignment.variable,
                        ast.text(assignment.init).map(str::to_owned),
                    ),
                    _ => (parameter, None),
                };
                let name = self.identifier_name(variable)?.to_owned();

                Some(Parameter {
                    slot: self.model.insert_variable(scope, &name),
                    name,
                    node: parameter,
                    default,
                })
            })
            .collect();
        let comment = function
            .assignment
            .and_then(|assignment| self.doc_at(assignment))
            .map(Arc::clone);
        let doc = self.with_written_types(node, comment);
        let data = self.model.function_mut(id);

        data.parameters = parameters;
        data.doc = doc;
        self.declare_variables(scope, node);

        id
    }
}
