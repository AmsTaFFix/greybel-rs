mod bundler;
mod output;
mod template;

use std::iter;

use bundler::Bundler;
use greybel_core::{ColumnSettings, NodeKind};
use greybel_documents::{
    AsyncResourceProvider, ImportKind, ModuleGraph, ModuleId, OnceSite, ResourceProvider, Uri,
};
use greybel_library::Library;
pub use output::Output;
use rustc_hash::FxHashSet;
pub(crate) use template::{
    REQUIRE, RUNTIME_NAMES, emit_multiline_string_function, multiline_string_helper,
};

use crate::emit::{BeautifyEmitter, DefaultEmitter, UglifyEmitter};
use crate::error::{Result, TranspileError};
use crate::minify::Minification;
use crate::options::BuildMode;
use crate::transpiler::Transpiler;

impl Transpiler<'_> {
    pub fn transpile_project(
        &self,
        entry: &Uri,
        provider: &impl ResourceProvider,
    ) -> Result<Vec<Output>> {
        let load_options = self.options().load_options();
        let graph = ModuleGraph::load(entry, &load_options, provider)?;

        self.transpile_graph(&graph)
    }

    pub async fn transpile_project_async(
        &self,
        entry: &Uri,
        provider: &impl AsyncResourceProvider,
    ) -> Result<Vec<Output>> {
        let load_options = self.options().load_options();
        let graph = ModuleGraph::load_async(entry, &load_options, provider).await?;

        self.transpile_graph(&graph)
    }

    pub fn transpile_graph(&self, graph: &ModuleGraph) -> Result<Vec<Output>> {
        let options = self.options();
        let Some(entry_module) = graph.entry() else {
            return Ok(Vec::new());
        };

        if let Some(cycle) = graph.cycle() {
            return Err(TranspileError::CircularDependency {
                from: cycle.from.clone(),
                to: cycle.to.clone(),
            });
        }

        if !options.simulation {
            Self::refuse_simulator_modules(graph)?;
        }

        if let Some(conflict) = graph.once_plan().conflicts().first() {
            return Err(TranspileError::OnceLoad {
                message: graph.describe_once_conflict(conflict),
            });
        }

        if !options.dev_mode {
            Self::refuse_exports_outside_modules(graph, entry_module)?;
        }

        match &options.mode {
            BuildMode::Default => {
                Bundler::new(DefaultEmitter, graph, options)?.build_outputs(entry_module)
            }
            BuildMode::Uglify(uglify) => {
                let minification =
                    Minification::analyze(&graph.dependency_order(entry_module), options);
                let emitter = UglifyEmitter::new(*uglify, minification);

                Bundler::new(emitter, graph, options)?.build_outputs(entry_module)
            }
            BuildMode::Beautify(beautify) => {
                let emitter = BeautifyEmitter::new(*beautify);

                Bundler::new(emitter, graph, options)?.build_outputs(entry_module)
            }
        }
    }

    fn refuse_simulator_modules(graph: &ModuleGraph) -> Result<()> {
        for importer in graph.ids().map(|id| graph.module(id)) {
            if let Some(edge) = importer
                .dependencies()
                .iter()
                .find(|edge| Library::is_simulator_only(&graph.module(edge.module).uri))
            {
                return Err(TranspileError::SimulatorModule {
                    importer: importer.uri.clone(),
                    module: graph.module(edge.module).uri.clone(),
                });
            }
        }

        Ok(())
    }

    fn refuse_exports_outside_modules(graph: &ModuleGraph, entry: ModuleId) -> Result<()> {
        let plan = graph.once_plan();
        let mut queue: Vec<ModuleId> = iter::once(entry)
            .chain(graph.native_imports(entry).iter().copied())
            .chain(graph.ids().filter(|&id| plan.is_inline(id)))
            .collect();
        let mut history = FxHashSet::default();

        while let Some(id) = queue.pop() {
            if !history.insert(id) {
                continue;
            }

            let module = graph.module(id);
            let ast = &module.ast;
            let export = ast
                .body()
                .iter()
                .find(|&&statement| match ast.kind(statement) {
                    NodeKind::Export(_) => true,
                    NodeKind::Class(class) => class.has_export,
                    _ => false,
                });

            if let Some(&export) = export {
                let position = ast
                    .lines()
                    .position(ast.span(export).start, ColumnSettings::default());

                return Err(TranspileError::ExportOutsideModule {
                    file: module.uri.slash_label(),
                    line: position.line,
                    column: position.character,
                });
            }

            queue.extend(
                module
                    .dependencies()
                    .iter()
                    .filter(|edge| {
                        edge.kind == ImportKind::Include
                            || plan.site(id, edge.node) == Some(&OnceSite::Include)
                    })
                    .map(|edge| edge.module),
            );
        }

        Ok(())
    }
}
