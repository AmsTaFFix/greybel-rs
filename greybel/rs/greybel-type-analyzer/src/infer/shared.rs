use std::sync::Arc;

use greybel_core::{Ast, Node, NodeId, NodeKind, Visitor};
use rustc_hash::{FxHashMap, FxHashSet};

use super::declarations::DeclarationTable;
use super::flow::{FlowState, SideEffect, SideEffectTable, Tracker};
use super::node_types::NodeTypeTable;
use super::pass::{Findings, Pass, Unit};
use super::{Document, Inference, MAX_PASSES, Program};
use crate::analysis::Analysis;
use crate::api::Api;
use crate::diagnostic::Diagnostic;
use crate::model::{Dependency, DocumentIndex, FunctionId, NameId, ReadLog, ScopeId};
use crate::program::RootKind;
use crate::types::TypeNotation;

/// More than `MAX_PASSES`: most passes run a few functions.
const MAX_LAYER_PASSES: usize = MAX_PASSES * 4;

/// The result for modules that many programs import, and what it takes to continue from it with the files of one of
/// these programs.
pub(crate) struct SharedInference {
    analysis: Analysis,
    declarations: DeclarationTable,
    flow: Tracker,
    function_side_effects: SideEffectTable,
    document_side_effects: Arc<FxHashMap<DocumentIndex, Arc<SideEffect>>>,
    atom_names: Vec<Arc<[NameId]>>,
    top_level_scopes: Vec<ScopeId>,
    function_count: usize,
    /// The functions of the last pass: a call context of an earlier one has old types.
    finished: FxHashSet<FunctionId>,
    /// The functions to infer again after a change: the body of a module counts as one, without the functions in it.
    readers: FxHashMap<Dependency, Vec<FunctionId>>,
    /// The files with functions that have a variable of this name.
    local_variables: FxHashMap<NameId, FxHashSet<DocumentIndex>>,
    findings: Findings,
    /// Those of `findings`, as text.
    deferred_diagnostics: Vec<Diagnostic>,
}

impl SharedInference {
    pub(crate) fn analysis(&self) -> &Analysis {
        &self.analysis
    }

    /// For diagnostics that don't come from inference.
    pub(crate) fn analysis_mut(&mut self) -> &mut Analysis {
        &mut self.analysis
    }

    pub(super) fn program<'a>(&self, documents: Vec<Document<'a>>, api: Api) -> Program<'a> {
        Program::with_shared(
            documents,
            api,
            self.atom_names.clone(),
            self.top_level_scopes.clone(),
        )
    }
}

/// The state of a program that continues from `SharedInference`. Each pass only runs the functions that read something
/// that changed since they last ran.
pub(super) struct Layer<'a> {
    shared: &'a SharedInference,
    readers: FxHashMap<Dependency, FxHashSet<FunctionId>>,
    /// The functions to run in this pass.
    stale: FxHashSet<FunctionId>,
    /// The functions that ran for this program.
    finished: FxHashSet<FunctionId>,
    findings: Findings,
    new_globals: FxHashSet<NameId>,
    /// The nodes outside of functions, for each file after the shared ones.
    top_level_nodes: Vec<Vec<NodeId>>,
    /// While the whole program is validated, the files to report on.
    checked_documents: Option<Vec<bool>>,
}

impl Layer<'_> {
    fn is_shared(&self, function: FunctionId) -> bool {
        function.index() < self.shared.function_count
    }

    /// Whether the last result for `function` holds.
    pub(super) fn is_settled(&self, function: FunctionId) -> bool {
        !self.stale.contains(&function)
            && (self.shared.finished.contains(&function) || self.finished.contains(&function))
    }

    pub(super) fn document_side_effect(&self, document: DocumentIndex) -> Option<&Arc<SideEffect>> {
        self.shared.document_side_effects.get(&document)
    }

    pub(super) fn is_checked(&self, document: DocumentIndex) -> bool {
        self.checked_documents
            .as_ref()
            .is_none_or(|documents| documents[document as usize])
    }
}

/// Finds the nodes outside of functions.
#[derive(Default)]
struct TopLevelSearch {
    nodes: Vec<NodeId>,
}

impl Visitor for TopLevelSearch {
    fn enter(&mut self, id: NodeId, node: &Node) -> bool {
        self.nodes.push(id);

        !matches!(node.kind, NodeKind::Function(_))
    }
}

impl TopLevelSearch {
    fn find(ast: &Ast) -> Vec<NodeId> {
        let mut search = Self::default();

        for &statement in ast.body() {
            ast.walk(statement, &mut search);
        }

        search.nodes
    }
}

impl<'a> Inference<'a> {
    /// Infers modules that nothing includes, without a program around them.
    pub(crate) fn run_shared(
        documents: Vec<Document<'a>>,
        api: Api,
        is_interrupted: &'a dyn Fn() -> bool,
    ) -> Option<SharedInference> {
        let mut inference = Inference::new(documents, api, is_interrupted);

        inference.insert_singleton_maps();
        inference.insert_builtin_maps();
        inference.declare_modules();

        let mut is_stable = false;

        for index in 0..MAX_PASSES {
            inference.run_modules(index);

            if is_interrupted() {
                return None;
            }

            if is_stable && !inference.pass.has_changes {
                break;
            }

            // Another pass, now with a log of what each function reads.
            is_stable = !inference.pass.has_changes;
            if is_stable {
                inference.model.log_reads();
            } else {
                inference.model.take_read_log();
            }
        }

        Some(inference.into_shared())
    }

    /// The maps that any program can extend, so that the shared functions depend on these and not on their absence.
    fn insert_builtin_maps(&mut self) {
        use greybel_symbols::types::{FUNC_REF, LIST, MAP, NUMBER, STRING};

        for name in [STRING, NUMBER, LIST, MAP, FUNC_REF] {
            self.builtin_type(name);
        }

        self.scope_map_type(ScopeId::Global);
    }

    fn run_modules(&mut self, index: usize) {
        self.pass = Pass::new(index, &self.previous);
        self.flow.state = FlowState::program_start();
        self.node_types.clear();
        self.define_types();

        for document in 0..self.program.documents.len() {
            let document = DocumentIndex::try_from(document).expect("fewer than 2^32 documents");

            if !(self.is_interrupted)() && self.pass.visits.documents.insert(document) {
                self.run_module(document);
            }
        }

        self.pass.finish_side_effects(&mut self.previous);
    }

    fn into_shared(mut self) -> SharedInference {
        let mut readers: FxHashMap<Dependency, Vec<FunctionId>> = FxHashMap::default();

        if let Some(log) = self.model.take_read_log() {
            for (dependency, reader) in log.into_reads() {
                readers.entry(dependency).or_default().push(reader);
            }
        }

        let mut local_variables: FxHashMap<NameId, FxHashSet<DocumentIndex>> = FxHashMap::default();

        for function in self.model.functions() {
            let document = self.model.function(function).site.document;

            for name in self.model.variable_names(ScopeId::Function(function)) {
                local_variables.entry(name).or_default().insert(document);
            }
        }

        let finished = self.pass.visits.units.keys().copied().flatten().collect();
        let findings = self.pass.findings.clone();
        let mut analysis = self.finish();

        analysis.share();

        let notation = TypeNotation::new(analysis.model(), analysis.types());
        let deferred_diagnostics = findings
            .deferred_diagnostics
            .iter()
            .map(|diagnostic| {
                let document = diagnostic.document();

                diagnostic.render(
                    notation.qualify_for_document(document),
                    self.program.ast(document),
                )
            })
            .collect();

        SharedInference {
            function_count: analysis.model().function_count(),
            finished,
            declarations: self.declarations.into_shared(),
            flow: self.flow.into_shared(),
            function_side_effects: self.previous.function_side_effects.into_shared(),
            document_side_effects: Arc::new(self.pass.document_side_effects),
            atom_names: self.program.atom_names,
            top_level_scopes: self.program.top_level_scopes,
            readers,
            local_variables,
            findings,
            deferred_diagnostics,
            analysis,
        }
    }

    /// Infers a program that imports `shared`, whose files come first in `documents`; the next one is the entry file.
    /// Also returns the shared files whose diagnostics are new lists, without those that don't come from inference.
    pub(crate) fn run_layer(
        documents: Vec<Document<'a>>,
        api: Api,
        shared: &'a SharedInference,
        is_interrupted: &'a dyn Fn() -> bool,
    ) -> Option<(Analysis, Vec<DocumentIndex>)> {
        let mut inference = Self::with_shared(documents, api, shared, is_interrupted);

        inference.model.log_changes();
        inference.declare();

        for index in 0..MAX_LAYER_PASSES {
            inference.pass = Pass::new(index, &inference.previous);
            inference.flow.state = FlowState::program_start();
            inference.model.log_reads();
            inference.clear_stale_types();
            inference.define_types();
            inference.run_program(RootKind::Program);
            inference.run_stale_functions();

            if is_interrupted() {
                return None;
            }

            if !inference.finish_layer_pass() {
                break;
            }
        }

        Some(inference.finish_layer(shared))
    }

    fn with_shared(
        documents: Vec<Document<'a>>,
        api: Api,
        shared: &'a SharedInference,
        is_interrupted: &'a dyn Fn() -> bool,
    ) -> Self {
        let (own, analysis) = (shared.top_level_scopes.len(), &shared.analysis);
        let mut model = analysis.model().clone();

        model.type_scope_mut().add_documents(
            documents[own..]
                .iter()
                .map(|document| document.uri.clone())
                .collect(),
            Self::type_visibility(&documents, own),
        );
        model.forget_program_state();

        let node_counts: Vec<usize> = documents[own..]
            .iter()
            .map(|document| document.ast.nodes().len())
            .collect();
        let mut references = analysis.references().clone();

        for &count in &node_counts {
            references.add_document(count);
        }

        let node_types =
            NodeTypeTable::with_shared(analysis.node_types().clone(), node_counts.into_iter());

        let mut inference = Self::from_parts(
            analysis.types().clone(),
            model,
            references,
            node_types,
            shared.program(documents, api),
            is_interrupted,
        );

        inference.program.add_names(&mut inference.model);
        inference.declarations = shared.declarations.copy_shared();
        inference.flow = shared.flow.copy_shared();
        inference.previous.function_side_effects = shared.function_side_effects.clone();
        inference.layer = Some(Layer {
            shared,
            readers: FxHashMap::default(),
            stale: FxHashSet::default(),
            finished: FxHashSet::default(),
            findings: Findings::default(),
            new_globals: FxHashSet::default(),
            top_level_nodes: inference
                .program
                .own_documents()
                .map(|document| TopLevelSearch::find(inference.program.ast(document)))
                .collect(),
            checked_documents: None,
        });

        inference
    }

    fn clear_stale_types(&mut self) {
        let Some(layer) = &self.layer else {
            return;
        };

        for (document, nodes) in self.program.own_documents().zip(&layer.top_level_nodes) {
            self.node_types.clear_nodes(document, nodes.iter().copied());
        }

        for &function in &layer.stale {
            let data = self.model.function(function);

            if data.context.is_some() {
                continue;
            }

            let (site, ast) = (data.site, self.program.ast(data.site.document));

            if site.node == ast.root() {
                self.node_types
                    .clear_nodes(site.document, TopLevelSearch::find(ast).into_iter());
            } else {
                self.node_types.clear_nodes(
                    site.document,
                    ast.descendants(site.node).filter(|&node| node != site.node),
                );
            }
        }
    }

    /// Runs the functions of this pass that the program did not reach.
    fn run_stale_functions(&mut self) {
        let Some(layer) = &self.layer else {
            return;
        };
        let mut functions: Vec<FunctionId> = layer
            .stale
            .iter()
            .copied()
            .filter(|&function| {
                layer.is_shared(function) || self.model.function(function).context.is_some()
            })
            .collect();

        // A module comes before its functions, which run with it.
        functions.sort_unstable();

        for function in functions {
            if self.pass.visits.units.contains_key(&Some(function)) {
                continue;
            }

            let data = self.model.function(function);
            let (site, scope) = (data.site, data.outer_scope);

            if let Some(context) = data.context {
                if self.pass.visits.contexts.insert(context) {
                    self.infer_call_context(context);
                }
            } else if site.node == self.program.ast(site.document).root() {
                self.run_module(site.document);
            } else {
                let position = (self.position.document, self.position.scope);

                (self.position.document, self.position.scope) = (site.document, scope);
                self.infer_function_body(site.node);
                (self.position.document, self.position.scope) = position;
            }
        }
    }

    /// Finds the functions that read what changed after they started, and returns whether another pass is due.
    fn finish_layer_pass(&mut self) -> bool {
        self.pass
            .function_side_effects
            .add_previous(&self.previous.function_side_effects);

        let effects = self
            .pass
            .function_side_effects
            .changed_sites(&self.previous.function_side_effects);

        self.pass.finish_side_effects(&mut self.previous);

        let reads = self.model.take_read_log();
        let changes = self.model.take_changes();
        let Some(layer) = &mut self.layer else {
            return false;
        };
        let visits = &self.pass.visits;

        for (dependency, reader) in reads.into_iter().flat_map(ReadLog::into_reads) {
            layer.readers.entry(dependency).or_default().insert(reader);
        }

        layer.finished.extend(visits.units.keys().flatten());
        layer.findings.replace_units(
            &visits.units.keys().copied().collect(),
            std::mem::take(&mut self.pass.findings),
        );
        layer.stale = visits.unstable_units.iter().copied().flatten().collect();

        let changes = changes.into_iter().enumerate().chain(
            effects
                .into_iter()
                .map(|site| (usize::MAX, Dependency::Effects(site))),
        );

        for (time, change) in changes {
            if let Dependency::Global(name) = change {
                layer.new_globals.insert(name);
            }

            let shared_readers = layer.shared.readers.get(&change).into_iter().flatten();
            let readers = layer.readers.get(&change).into_iter().flatten();

            layer
                .stale
                .extend(shared_readers.chain(readers).filter(|&&reader| {
                    visits
                        .units
                        .get(&Some(reader))
                        .is_none_or(|&start| start <= time)
                }));
        }

        self.pass.has_changes || !layer.stale.is_empty()
    }

    fn finish_layer(mut self, shared: &SharedInference) -> (Analysis, Vec<DocumentIndex>) {
        let layer = self.layer.as_mut().expect("the program is a layer");
        let root = self.program.root;
        let mut checked: FxHashSet<DocumentIndex> = layer
            .finished
            .iter()
            .filter(|&&function| layer.is_shared(function))
            .map(|&function| self.model.function(function).site.document)
            .chain(
                layer
                    .new_globals
                    .iter()
                    .filter_map(|name| shared.local_variables.get(name))
                    .flatten()
                    .copied(),
            )
            .collect();
        let notation = TypeNotation::new(&self.model, &self.types);

        // A message can name a type that changed without the function that it is about.
        for (diagnostic, text) in shared
            .findings
            .deferred_diagnostics
            .iter()
            .zip(&shared.deferred_diagnostics)
        {
            let document = diagnostic.document();

            if !checked.contains(&document)
                && diagnostic.render(
                    notation.qualify_for_document(document),
                    self.program.ast(document),
                ) != *text
            {
                checked.insert(document);
            }
        }

        let finished = &layer.finished;
        let is_valid = |unit: Unit| unit.is_none_or(|function| !finished.contains(&function));
        let mut findings = std::mem::take(&mut layer.findings);

        findings.reports.extend(
            shared
                .findings
                .reports
                .iter()
                .filter(|report| checked.contains(&report.document) && is_valid(report.unit))
                .cloned(),
        );
        findings.deferred_diagnostics.extend(
            shared
                .findings
                .deferred_diagnostics
                .iter()
                .filter(|diagnostic| {
                    checked.contains(&diagnostic.document()) && is_valid(diagnostic.unit())
                })
                .cloned(),
        );
        findings.conformances.extend(
            shared
                .findings
                .conformances
                .iter()
                .filter(|(unit, _)| is_valid(*unit)),
        );
        findings.container_targets.extend(
            shared
                .findings
                .container_targets
                .iter()
                .filter(|(unit, _)| is_valid(*unit)),
        );
        findings.container_mutations.extend(
            shared
                .findings
                .container_mutations
                .iter()
                .filter(|(unit, _)| is_valid(*unit)),
        );
        self.pass.findings = findings;
        layer.checked_documents = Some(
            (0..)
                .take(self.program.documents.len())
                .map(|document| document >= root || checked.contains(&document))
                .collect(),
        );

        let mut analysis = self.finish();
        let mut checked: Vec<DocumentIndex> = checked.into_iter().collect();

        checked.sort_unstable();
        analysis.add_shared_diagnostics(&shared.analysis, &checked);

        (analysis, checked)
    }
}
