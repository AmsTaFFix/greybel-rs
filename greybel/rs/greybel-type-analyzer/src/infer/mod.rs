mod annotation;
mod assignment;
mod call;
mod conformance;
mod constant;
mod context;
mod custom;
mod declarations;
mod declare;
mod directive;
mod expression;
mod flow;
mod function;
mod generic;
mod instance;
mod member;
mod mutation;
mod node_types;
mod pass;
mod position;
mod reference;
mod shared;
mod statement;
mod trust;
mod type_scope;
mod type_statement;
mod validation;

use std::ops::Range;
use std::sync::Arc;

use declarations::DeclarationTable;
use expression::TypeBufferPool;
use flow::{FlowState, Tracker};
use greybel_core::{Ast, Atom, NodeId, NodeKind, Span};
use greybel_documents::{ImportKind, OncePlan, ProgramGraph, Uri};
use member::ApiMethodTable;
use node_types::NodeTypeTable;
use pass::{Pass, PreviousPass, Report};
use position::Position;
use rustc_hash::FxHashMap;
use shared::Layer;
pub(crate) use shared::SharedInference;

use crate::analysis::{Analysis, ReferenceTable};
use crate::annotation::CommentTable;
use crate::api::Api;
use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::lookup::Lookup;
use crate::model::{
    DocumentIndex, FunctionId, MapId, MapOrigin, NameId, ScopeId, SemanticModel, SlotId,
};
use crate::program::RootKind;
use crate::types::{Type, TypeId, TypeNotation, TypeTable};

const MAX_PASSES: usize = 32;

pub(crate) struct Document<'a> {
    pub uri: Uri,
    pub ast: &'a Ast,
    pub comments: &'a CommentTable,
    pub dependencies: FxHashMap<NodeId, (ImportKind, DocumentIndex)>,
}

struct Program<'a> {
    documents: Vec<Document<'a>>,
    atom_names: Vec<Arc<[NameId]>>,
    api: Api,
    /// The entry file. Those before it are shared with other programs.
    root: DocumentIndex,
    top_level_scopes: Vec<ScopeId>,
    once_plan: OncePlan<DocumentIndex>,
}

impl<'a> Program<'a> {
    fn new(documents: Vec<Document<'a>>, api: Api, model: &mut SemanticModel) -> Self {
        let mut program = Self::with_shared(documents, api, Vec::new(), Vec::new());

        program.add_names(model);

        program
    }

    /// The program of the document after the shared ones, which the lists describe.
    fn with_shared(
        documents: Vec<Document<'a>>,
        api: Api,
        atom_names: Vec<Arc<[NameId]>>,
        mut top_level_scopes: Vec<ScopeId>,
    ) -> Self {
        let root =
            DocumentIndex::try_from(top_level_scopes.len()).expect("fewer than 2^32 documents");

        top_level_scopes.resize(documents.len(), ScopeId::Global);

        let mut program = Self {
            documents,
            atom_names,
            api,
            root,
            top_level_scopes,
            once_plan: OncePlan::default(),
        };

        if !program.documents.is_empty() {
            program.once_plan = OncePlan::new(&program);
        }

        program
    }

    fn add_names(&mut self, model: &mut SemanticModel) {
        for document in &self.documents[self.root as usize..] {
            let texts = document.ast.nodes().atoms().texts();

            self.atom_names
                .push(texts.map(|text| model.insert_name(text)).collect());
        }
    }

    /// Without those that are shared with other programs.
    fn own_documents(&self) -> Range<DocumentIndex> {
        let count =
            DocumentIndex::try_from(self.documents.len()).expect("fewer than 2^32 documents");

        self.root..count
    }

    fn document(&self, document: DocumentIndex) -> &Document<'a> {
        &self.documents[document as usize]
    }

    fn ast(&self, document: DocumentIndex) -> &'a Ast {
        self.documents[document as usize].ast
    }

    fn atom_name(&self, document: DocumentIndex, atom: Atom) -> NameId {
        self.atom_names[document as usize][atom.index()]
    }

    fn top_level_scope(&self, document: DocumentIndex) -> ScopeId {
        self.top_level_scopes[document as usize]
    }
}

impl ProgramGraph for Program<'_> {
    type Id = DocumentIndex;

    fn entry(&self) -> DocumentIndex {
        self.root
    }

    fn ast(&self, file: DocumentIndex) -> &Ast {
        self.documents[file as usize].ast
    }

    fn directives(&self, file: DocumentIndex) -> Vec<(NodeId, ImportKind, DocumentIndex)> {
        self.document(file)
            .dependencies
            .iter()
            .map(|(&node, &(kind, target))| (node, kind, target))
            .collect()
    }
}

pub(crate) struct Inference<'a> {
    types: TypeTable,
    model: SemanticModel,
    references: ReferenceTable,
    program: Program<'a>,
    declarations: DeclarationTable,
    node_types: NodeTypeTable,
    pass: Pass,
    position: Position,
    flow: Tracker,
    previous: PreviousPass,
    layer: Option<Layer<'a>>,
    api_methods: ApiMethodTable,
    type_buffers: TypeBufferPool,
    is_interrupted: &'a dyn Fn() -> bool,
}

impl<'a> Inference<'a> {
    /// `None` once `is_interrupted`, which is asked before each statement.
    pub(crate) fn run(
        documents: Vec<Document<'a>>,
        api: Api,
        root_kind: RootKind,
        is_interrupted: &'a dyn Fn() -> bool,
    ) -> Option<Analysis> {
        let mut inference = Self::new(documents, api, is_interrupted);

        inference.insert_singleton_maps();

        if root_kind == RootKind::Module {
            inference.declare_module_root();
        }

        inference.declare();
        for index in 0..MAX_PASSES {
            inference.pass = Pass::new(index, &inference.previous);
            inference.flow.state = FlowState::program_start();
            inference.node_types.clear();

            inference.define_types();

            inference.run_program(root_kind);

            if is_interrupted() {
                return None;
            }

            inference.pass.finish_side_effects(&mut inference.previous);
            if !inference.pass.has_changes {
                break;
            }
        }

        Some(inference.finish())
    }

    fn new(documents: Vec<Document<'a>>, api: Api, is_interrupted: &'a dyn Fn() -> bool) -> Self {
        let mut model = SemanticModel::default();

        model.type_scope_mut().set_documents(
            documents
                .iter()
                .map(|document| document.uri.clone())
                .collect(),
            Self::type_visibility(&documents, 0),
        );

        let program = Program::new(documents, api, &mut model);

        let node_counts = || {
            program
                .documents
                .iter()
                .map(|document| document.ast.nodes().len())
        };

        Self::from_parts(
            TypeTable::default(),
            model,
            ReferenceTable::new(node_counts()),
            NodeTypeTable::new(node_counts()),
            program,
            is_interrupted,
        )
    }

    fn from_parts(
        types: TypeTable,
        model: SemanticModel,
        references: ReferenceTable,
        node_types: NodeTypeTable,
        program: Program<'a>,
        is_interrupted: &'a dyn Fn() -> bool,
    ) -> Self {
        Self {
            types,
            model,
            references,
            node_types,
            position: Position::new(program.root),
            program,
            declarations: DeclarationTable::default(),
            pass: Pass::default(),
            flow: Tracker::default(),
            previous: PreviousPass::default(),
            layer: None,
            api_methods: ApiMethodTable::default(),
            type_buffers: TypeBufferPool::default(),
            is_interrupted,
        }
    }

    fn run_program(&mut self, root_kind: RootKind) {
        let root = self.program.root;

        self.pass.visits.documents.insert(root);
        self.enter_unit(None);

        for file in self.program.once_plan.prelude().to_vec() {
            self.run_once_file(file);
        }

        if root_kind == RootKind::Module {
            self.enter_module_root();
        }

        self.infer_block(self.program.ast(root).body());
    }

    /// Whether the diagnostics of the document are due, not taken over from the shared result.
    pub(crate) fn is_checked(&self, document: DocumentIndex) -> bool {
        self.layer
            .as_ref()
            .is_none_or(|layer| layer.is_checked(document))
    }

    pub(crate) fn checked_documents(&self) -> Vec<DocumentIndex> {
        (0..)
            .zip(&self.program.documents)
            .map(|(document, _)| document)
            .filter(|&document| self.is_checked(document))
            .collect()
    }

    /// Whether `function` has a shared result that holds for this program too.
    pub(crate) fn is_settled(&self, function: FunctionId) -> bool {
        self.layer
            .as_ref()
            .is_some_and(|layer| layer.is_settled(function))
            // A loop repeats its functions, as it drops what it found out before.
            && !self.pass.visits.units.contains_key(&Some(function))
            && (self.model.function(function).context.is_some() || self.is_unit(function))
    }

    fn finish(&mut self) -> Analysis {
        self.link_members();
        self.validate_variables();
        self.validate_deprecated_uses();
        self.validate_declarations();
        self.validate_inheritance();
        self.validate_implementations();
        self.validate_implicit_any();
        self.validate_signature_annotations();
        self.validate_type_names();
        self.validate_typeof_tests();
        self.validate_once_loads();
        for document in self.checked_documents() {
            let source = self.program.document(document);
            let (comments, lines) = (source.comments, source.ast.lines());

            for block in &comments.blocks {
                for tag in &block.doc.invalid_tags {
                    self.pass.findings.reports.push(Report {
                        document,
                        unit: None,
                        diagnostic: Diagnostic::new(
                            DiagnosticKind::InvalidAnnotation,
                            lines,
                            block.spans[tag.line],
                            tag.message.clone(),
                        ),
                    });
                }
            }
        }

        self.finish_type_names();

        let notation = TypeNotation::new(&self.model, &self.types);
        let deferred_entries: Vec<(DocumentIndex, Diagnostic)> = self
            .pass
            .findings
            .deferred_diagnostics
            .iter()
            .map(|diagnostic| {
                let document = diagnostic.document();
                let ast = self.program.ast(document);

                (
                    document,
                    diagnostic.render(notation.qualify_for_document(document), ast),
                )
            })
            .collect();
        let mut diagnostics = vec![Vec::new(); self.program.documents.len()];

        let reports = std::mem::take(&mut self.pass.findings.reports)
            .into_iter()
            .map(|report| (report.document, report.diagnostic));

        for (document, diagnostic) in reports.chain(deferred_entries) {
            diagnostics[document as usize].push(diagnostic);
        }

        for list in &mut diagnostics {
            Diagnostic::sort(list);
        }

        Analysis::new(
            self.program.api,
            std::mem::take(&mut self.types),
            std::mem::take(&mut self.model),
            self.node_types.take(),
            std::mem::take(&mut self.references),
            diagnostics,
        )
    }

    pub(crate) fn ast(&self) -> &'a Ast {
        self.program.ast(self.position.document)
    }

    pub(crate) fn lookup(&mut self) -> Lookup<'_> {
        Lookup::new(&mut self.types, &self.model, self.program.api)
    }

    pub(crate) fn identifier_name(&self, node: NodeId) -> Option<&'a str> {
        let ast = self.ast();

        match ast.kind(node) {
            NodeKind::Identifier(identifier) => Some(ast.resolve(identifier.name)),
            _ => None,
        }
    }

    pub(crate) fn widen(&mut self, slot: SlotId, ty: TypeId) {
        let Some(current) = self.model.written_slot_type(slot) else {
            self.pass.has_changes |= self.model.widen(&mut self.types, slot, ty);

            return;
        };
        let union_type = self.types.union(current, ty);
        let specialized_type = self.merge_generic_instances(union_type);

        self.pass.has_changes |= self.model.replace_slot_type(slot, specialized_type);
    }

    pub(crate) fn identifier_name_id(&self, node: NodeId) -> Option<NameId> {
        match self.ast().kind(node) {
            NodeKind::Identifier(identifier) => Some(self.atom_name(identifier.name)),
            _ => None,
        }
    }

    pub(crate) fn atom_name(&self, atom: Atom) -> NameId {
        self.program.atom_name(self.position.document, atom)
    }

    pub(crate) fn resolve_variable(&self, name: NameId) -> Option<SlotId> {
        self.model
            .visible_variables(self.position.scope, name)
            .find(|&slot| !self.flow.state.has_no_assignment(slot))
    }

    fn insert_singleton_maps(&mut self) {
        for &function in self.program.api.singleton_map_functions() {
            let map = self.model.insert_map(MapOrigin::Singleton(function));
            let data = self.model.map(map);
            let (key, value) = (data.dynamic_key, data.dynamic_value);
            let ty = self.object_type(map);

            self.widen(key, TypeId::ANY);
            self.widen(value, TypeId::ANY);
            self.model.insert_singleton_type(function, ty);
        }
    }

    pub(crate) fn object_type(&mut self, map: MapId) -> TypeId {
        self.types.insert(Type::Object(map))
    }

    pub(crate) fn register_node_type(&mut self, node: NodeId, ty: TypeId) {
        if self.position.context.current.is_some() {
            return;
        }

        self.node_types
            .register(&mut self.types, self.position.site(node), ty);
    }

    pub(crate) fn add_reference(&mut self, node: NodeId, slots: &[SlotId]) {
        self.references
            .add_reference(self.position.site(node), slots);
    }

    pub(crate) fn add_definition(&mut self, node: NodeId, slots: &[SlotId]) {
        self.references
            .add_definition(self.position.site(node), slots);
    }

    pub(crate) fn report(&mut self, kind: DiagnosticKind, node: NodeId, message: String) {
        if self.position.context.current.is_some() {
            return;
        }

        self.report_in(self.position.document, kind, node, message);
    }

    pub(crate) fn report_in(
        &mut self,
        document: DocumentIndex,
        kind: DiagnosticKind,
        node: NodeId,
        message: String,
    ) {
        let ast = self.program.ast(document);

        self.report_span(document, kind, ast.span(node), message);
    }

    pub(crate) fn report_span(
        &mut self,
        document: DocumentIndex,
        kind: DiagnosticKind,
        span: Span,
        message: String,
    ) {
        let lines = self.program.ast(document).lines();

        self.pass.findings.reports.push(Report {
            document,
            unit: self.position.unit,
            diagnostic: Diagnostic::new(kind, lines, span, message),
        });
    }
}
