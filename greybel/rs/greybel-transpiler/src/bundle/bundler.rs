use greybel_documents::{ImportKind, ModuleGraph, ModuleId};
use rustc_hash::FxHashSet;

use super::output::{Output, Part, PendingOutput};
use super::template::{HEADER, MODULE, Template, emit_boilerplate, emit_multiline_string_function};
use crate::emit::{ConstantTable, DirectiveEmitter, EmitFlags, EmitState, Emitter};
use crate::error::Result;
use crate::names::{Charset, NameTable};
use crate::options::TranspileOptions;

pub(super) struct Bundler<'a, E> {
    emitter: E,
    graph: &'a ModuleGraph,
    options: &'a TranspileOptions,
    template: Template,
    namespaces: Vec<String>,
    constants: ConstantTable,
    once_file_visits: FxHashSet<ModuleId>,
    collected_modules: FxHashSet<ModuleId>,
}

impl<'a, E: Emitter> Bundler<'a, E> {
    pub(super) fn new(
        mut emitter: E,
        graph: &'a ModuleGraph,
        options: &'a TranspileOptions,
    ) -> Result<Self> {
        let template = Template::new(emit_boilerplate(&mut emitter, MODULE, options)?);

        Ok(Self {
            emitter,
            graph,
            options,
            template,
            namespaces: module_namespaces(graph, options.obfuscation),
            constants: ConstantTable::from_asts(graph.ids().map(|id| &*graph.module(id).ast)),
            once_file_visits: FxHashSet::default(),
            collected_modules: FxHashSet::default(),
        })
    }

    pub(super) fn build_outputs(mut self, entry_module: ModuleId) -> Result<Vec<Output>> {
        let graph = self.graph;
        let native_imports = graph.native_imports(entry_module);
        let mut main_modules = self.wrap_modules(entry_module)?;

        for file in graph
            .ids()
            .filter(|&file| graph.once_plan().is_inline(file))
        {
            self.collect(entry_module, file, &mut main_modules)?;
        }

        let native_modules = native_imports
            .iter()
            .map(|&native_module| self.wrap_modules(native_module))
            .collect::<Result<Vec<_>>>()?;
        let has_modules =
            !main_modules.is_empty() || native_modules.iter().any(|parts| !parts.is_empty());
        let header =
            Part::without_origins(emit_boilerplate(&mut self.emitter, HEADER, self.options)?);
        let multiline_string = emit_multiline_string_function(
            &mut self.emitter,
            graph.dependency_order(entry_module).into_iter(),
            graph.ids().map(|id| graph.module(id)).flat_map(|module| {
                module
                    .ast
                    .injects
                    .iter()
                    .filter_map(|&id| module.injection(id))
            }),
            self.options,
        )?;

        let mut output = PendingOutput::default();

        if let Some(function) = multiline_string {
            output.push(&Part::without_origins(function));
        }

        let preamble = self.emitter.preamble(&EmitState::from_module(
            graph,
            &self.namespaces,
            entry_module,
            self.options,
        ));

        for line in preamble {
            output.push(&Part::without_origins(line));
        }

        if has_modules {
            output.push(&header);
        }

        for module in &main_modules {
            output.push(module);
        }

        if !graph.once_plan().prelude().is_empty() {
            output.push(&self.emit_prelude(entry_module)?);
        }

        output.push(&self.emit_module(entry_module)?);

        let mut outputs = vec![output.finish(graph.module(entry_module).uri.clone(), graph)];

        for (&native_module, parts) in native_imports.iter().zip(&native_modules) {
            let mut output = PendingOutput::default();

            for part in parts {
                output.push(part);
            }

            output.push(&self.emit_module(native_module)?);
            outputs.push(output.finish(graph.module(native_module).uri.clone(), graph));
        }

        Ok(outputs)
    }

    fn wrap_modules(&mut self, root: ModuleId) -> Result<Vec<Part>> {
        let mut parts = Vec::new();

        self.collect(root, root, &mut parts)?;

        Ok(parts)
    }

    fn collect(&mut self, root: ModuleId, id: ModuleId, parts: &mut Vec<Part>) -> Result<()> {
        if id != root && !self.collected_modules.insert(id) {
            return Ok(());
        }

        let graph = self.graph;
        let module = graph.module(id);

        if id != root && module.is_imported() {
            let code = self.emit_module(id)?;

            parts.push(self.template.fill(&self.namespaces[id.index()], &code));
        }

        for edge in module.dependencies() {
            if edge.kind != ImportKind::NativeImport {
                self.collect(root, edge.module, parts)?;
            }
        }

        Ok(())
    }

    fn emit_module(&mut self, id: ModuleId) -> Result<Part> {
        self.emit_with_state(id, |emitter, state| {
            let root = state.ast().root();

            emitter.emit(state, root, EmitFlags::default())
        })
    }

    fn emit_prelude(&mut self, entry: ModuleId) -> Result<Part> {
        self.emit_with_state(entry, |emitter, state| {
            let Some(graph) = state.graph() else {
                return Ok(());
            };

            for file in state.take_new_files(graph.once_plan().prelude()) {
                emitter.emit_once_files(state, &[file])?;
                if !graph.once_plan().is_inline(file) {
                    state.push_eol();
                }
            }

            Ok(())
        })
    }

    fn emit_with_state(
        &mut self,
        id: ModuleId,
        emit: impl FnOnce(&mut E, &mut EmitState<'_>) -> Result<()>,
    ) -> Result<Part> {
        let state = EmitState::from_module(self.graph, &self.namespaces, id, self.options)
            .with_constants(&self.constants);
        let mut state = state.with_once_file_visits(std::mem::take(&mut self.once_file_visits));
        let result = emit(&mut self.emitter, &mut state);
        let (output, once_file_visits) = state.into_parts();

        self.once_file_visits = once_file_visits;
        result?;

        let origins = output.origins().to_vec();

        Ok(Part::new(self.emitter.finish(output), &origins))
    }
}

fn module_namespaces(graph: &ModuleGraph, obfuscation: bool) -> Vec<String> {
    let mut name_table = NameTable::new(Charset::build_module_charset(obfuscation).chars());

    graph
        .ids()
        .map(|id| {
            let label = graph.module(id).uri.slash_label();

            name_table.create(&label).unwrap_or(&label).to_owned()
        })
        .collect()
}
