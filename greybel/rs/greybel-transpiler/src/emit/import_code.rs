use greybel_core::NodeId;
use greybel_core::syntax::greyscript::ImportCode;
use greybel_documents::{ModuleId, OnceSite};
use greybel_symbols::contextual_keywords::{NO_EMIT, NO_EVAL, OVERRIDE};
use greybel_symbols::delimiters::{LINE_COMMENT, STATEMENT_SEPARATOR};

use super::EmitState;

impl<'a> EmitState<'a> {
    pub(super) fn push_import_code_source(&mut self, node: &ImportCode, include_flags: bool) {
        let original_directory = self.read(node.original_directory);

        self.push_fmt(format_args!("import_code(\"{original_directory}\")"));
        if !include_flags {
            return;
        }

        let mut flags = Vec::new();

        if !node.evaluation {
            flags.push(NO_EVAL.to_owned());
        }

        if !node.emission {
            flags.push(NO_EMIT.to_owned());
        }

        let directory = self.read(node.directory);

        if directory != original_directory {
            flags.push(format!("{OVERRIDE}={directory}"));
        }

        if !flags.is_empty() {
            self.push_fmt(format_args!(
                "{LINE_COMMENT}{}{STATEMENT_SEPARATOR}",
                flags.join(STATEMENT_SEPARATOR)
            ));
        }
    }

    #[must_use]
    pub fn once_site(&self, id: NodeId) -> Option<&'a OnceSite<ModuleId>> {
        self.graph()?.once_plan().site(self.module_id()?, id)
    }

    pub fn take_once_files(&mut self, id: NodeId) -> Vec<ModuleId> {
        let Some(graph) = self.graph() else {
            return Vec::new();
        };

        if self.output_module() != graph.entry() {
            return Vec::new();
        }

        let Some(OnceSite::Run(run)) = self.once_site(id) else {
            return Vec::new();
        };

        self.take_new_files(run)
    }

    pub fn take_new_files(&mut self, files: &[ModuleId]) -> Vec<ModuleId> {
        files
            .iter()
            .copied()
            .filter(|&file| self.once_file_visits_mut().insert(file))
            .collect()
    }

    #[must_use]
    pub fn output_path(&self, file: ModuleId) -> String {
        let uri = &self
            .graph()
            .expect("output files only exist when bundling")
            .module(file)
            .uri;

        self.options()
            .path_mapping
            .as_ref()
            .map_or_else(|| uri.slash_label(), |mapping| mapping.map(uri))
    }
}
