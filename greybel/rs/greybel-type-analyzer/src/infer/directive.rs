use greybel_core::{NodeId, NodeKind, Span};
use greybel_documents::{ImportKind, OnceConflict, OnceSite};
use greybel_symbols::contextual_keywords::EXPORT;
use greybel_symbols::names::{EXPORTS, MODULE};

use super::Inference;
use crate::diagnostic::DiagnosticKind;
use crate::model::{DocumentIndex, KeyRef, MapId, MapOrigin, ScopeId};
use crate::types::TypeId;

impl Inference<'_> {
    pub(crate) fn dependency(&self, node: NodeId) -> Option<(ImportKind, DocumentIndex)> {
        self.program
            .document(self.position.document)
            .dependencies
            .get(&node)
            .copied()
    }

    pub(crate) fn infer_dependency(&mut self, node: NodeId) -> Option<TypeId> {
        let (kind, target) = self.dependency(node)?;

        if !kind.runs_code() {
            return None;
        }

        let kind = if kind.is_once() {
            match self
                .program
                .once_plan
                .site(self.position.document, node)
                .cloned()
            {
                Some(OnceSite::Include) => ImportKind::Include,
                Some(OnceSite::Run(run)) => {
                    if kind == ImportKind::NativeImport
                        && self.position.is_once_file
                        && !self.is_at_head(node)
                    {
                        self.report(
                            DiagnosticKind::MisplacedImportCode,
                            node,
                            "Place this \"import_code\" at the start of the file; the build moves it to the entry file before this file's code.".to_owned(),
                        );
                    }

                    for file in run {
                        self.run_once_file(file);
                    }

                    return None;
                }
                None => return None,
            }
        } else {
            kind
        };
        let top_level = self.program.top_level_scope(target);
        let module = (kind == ImportKind::Import).then(|| {
            let map = self.model.insert_map(MapOrigin::Module(target));

            self.object_type(map)
        });

        if self.pass.visits.documents.insert(target) {
            let previous = (self.position.document, self.position.scope);
            // Modules have isolated flow state; only their side effects propagate to importers.
            let importer = module.map(|_| self.flow.enter_body());

            self.position.document = target;
            if kind == ImportKind::Import {
                self.position.scope = top_level;
            }

            if let Some(module) = module {
                let slot = self.model.insert_variable(top_level, MODULE);

                self.widen(slot, module);
                self.flow
                    .unassign_variables(&self.model, top_level, &[slot]);
            }

            let body = self.ast().body();
            let previous_once_file = self.position.is_once_file;

            self.position.is_once_file = false;
            self.flow.begin_side_effect(module.map(|_| top_level));
            self.infer_block(body);
            self.position.is_once_file = previous_once_file;
            (self.position.document, self.position.scope) = previous;

            let side_effect = self.end_document_side_effect(target);

            if let Some(importer) = importer {
                self.flow.exit_body(importer);
                self.flow.apply_side_effect(
                    &self.program,
                    &self.model,
                    self.position.scope,
                    &side_effect,
                );
            }
        } else if let Some(side_effect) = self.document_side_effect(target) {
            // Includes rerun their code; modules run once at an import site that inference cannot determine.
            self.flow.apply_side_effect(
                &self.program,
                &self.model,
                self.position.scope,
                &side_effect,
            );
        }

        let module = module?;

        Some(self.lookup().member_type(module, KeyRef::String(EXPORTS)))
    }

    pub(super) fn declare_module_root(&mut self) {
        self.program.top_level_scopes[0] = self.module_scope(0);
    }

    pub(super) fn enter_module_root(&mut self) {
        let scope = self.program.top_level_scope(0);
        let map = self.model.insert_map(MapOrigin::Module(0));
        let module = self.object_type(map);
        let slot = self.model.insert_variable(scope, MODULE);

        self.widen(slot, module);
        self.flow.unassign_variables(&self.model, scope, &[slot]);
        self.position.scope = scope;
    }

    pub(crate) fn run_once_file(&mut self, file: DocumentIndex) {
        if !self.pass.visits.documents.insert(file) {
            return;
        }

        let previous = (self.position.document, self.position.is_once_file);

        self.position.document = file;
        self.position.is_once_file = true;
        self.flow.begin_side_effect(None);
        self.infer_block(self.ast().body());
        (self.position.document, self.position.is_once_file) = previous;

        let _ = self.end_document_side_effect(file);
    }

    pub(crate) fn validate_once_loads(&mut self) {
        let plan = &self.program.once_plan;
        let mut reports = Vec::new();

        for conflict in plan.conflicts() {
            let kind = match conflict {
                OnceConflict::MixedLoad { .. } => DiagnosticKind::MixedOnceLoad,
                OnceConflict::IncludeOnceInBlock { .. } => DiagnosticKind::MisplacedIncludeOnce,
            };
            let message = conflict.message(
                |file| self.program.document(file).uri.label(),
                |site| {
                    let ast = self.program.ast(site.file);

                    format!(
                        "{}:{}",
                        self.program.document(site.file).uri.label(),
                        ast.lines().line(ast.span(site.node).start)
                    )
                },
            );

            for site in conflict.sites() {
                reports.push((*site, kind, message.clone()));
            }
        }

        for &site in plan.block_imports() {
            reports.push((
                site,
                DiagnosticKind::ImportCodeInBlock,
                "Grey Hack inserts the file here: its code runs each time this block runs, and in a function its names are locals of the function.".to_owned(),
            ));
        }

        for (site, kind, message) in reports {
            self.report_in(site.file, kind, site.node, message);
        }
    }

    /// Only an imported module has a `module`; in the main program `export` stops with Undefined Identifier.
    pub(crate) fn validate_export(&mut self, node: NodeId) {
        if self.position.context.current.is_some()
            || self.program.top_level_scope(self.position.document) != ScopeId::Global
        {
            return;
        }

        let start = self.ast().span(node).start;
        let keyword = Span::new(
            start,
            start + u32::try_from(EXPORT.len()).expect("a keyword is short"),
        );

        self.report_span(
            self.position.document,
            DiagnosticKind::ExportOutsideModule,
            keyword,
            "\"export\" only works in a module loaded with #import; here it runs in the main program, which has no \"module\".".to_owned(),
        );
    }

    /// Creates the `module.exports` map shared by a module's includes.
    pub(crate) fn insert_exports_map(&mut self) {
        let name = self.model.insert_name(MODULE);
        let module = match self.resolve_variable(name) {
            Some(slot) => self.model.slot_type(slot),
            None => self.builtin_type(MODULE).unwrap_or(TypeId::ANY),
        };
        let modules: Vec<(MapId, DocumentIndex)> = self
            .types
            .object_maps(module)
            .filter_map(|map| match self.model.map(map).origin {
                MapOrigin::Module(document) => Some((map, document)),
                _ => None,
            })
            .collect();

        for (module, document) in modules {
            let exports = self.model.insert_map(MapOrigin::Exports(document));
            let exports_type = self.object_type(exports);
            let slot = self.model.insert_entry(module, KeyRef::String(EXPORTS));

            self.widen(slot, exports_type);
        }
    }

    fn is_at_head(&self, node: NodeId) -> bool {
        let ast = self.ast();
        let body = ast.body();
        let Some(position) = body.iter().position(|&statement| statement == node) else {
            return false;
        };

        body[..position].iter().all(|&statement| {
            matches!(
                ast.kind(statement),
                NodeKind::ImportCode(_) | NodeKind::Noop(_)
            )
        })
    }

    pub(crate) fn infer_directive(&mut self, node: NodeId) -> TypeId {
        let ast = self.ast();

        match ast.kind(node) {
            NodeKind::Import(import) => {
                let exports = self.infer_dependency(node).unwrap_or(TypeId::ANY);

                if let Some(name) = self.identifier_name(import.name) {
                    let slot = self.model.insert_variable(self.position.scope, name);

                    self.widen(slot, exports);
                    self.flow.add_assignment(self.position.scope, slot);
                    self.flow.state.assign(slot, exports);
                    self.add_definition(import.name, &[slot]);

                    self.register_node_type(import.name, exports);
                }

                for &binding in ast.list(import.bindings) {
                    self.infer_statement(binding);
                }

                TypeId::NULL
            }
            NodeKind::Include(_) | NodeKind::ImportCode(_) => {
                self.infer_dependency(node);

                TypeId::NULL
            }
            NodeKind::Envar(_) | NodeKind::Inject(_) | NodeKind::File(_) => TypeId::STRING,
            NodeKind::Line(_) => TypeId::NUMBER,
            _ => TypeId::NULL,
        }
    }
}
