use gen_lsp_types as lsp;
use greybel_documents::Uri;
use greybel_library::Library;
use greybel_type_analyzer::{Analyzer, Diagnostic, RootKind};

use crate::server::Server;
use crate::to_lsp::{DiagnosticOmission, ToLsp};

impl Server {
    pub(in crate::server) fn publish_diagnostics(&mut self) {
        for uri in self.documents.uris() {
            if self.has_queued_input() {
                return;
            }

            if self.fetch_handle.has_active_fetch(&uri) {
                continue;
            }

            let can_report = self.settings.features.diagnostics && !Library::is_module(&uri);
            let programs = if can_report {
                self.load_programs(&uri)
            } else {
                Vec::new()
            };

            if std::iter::once(&uri)
                .chain(&programs)
                .any(|program| self.fetch_handle.has_active_fetch(program))
            {
                continue;
            }

            let (programs, modules) = self.split_module_roots(&uri, programs);

            if can_report && !self.analyze_roots(&programs, &modules) {
                return;
            }

            let Some(document) = self.documents.get(&uri) else {
                continue;
            };
            let diagnostics = if can_report {
                self.collect_diagnostics(&uri, &programs, &modules)
            } else {
                Vec::new()
            };

            if self.published_diagnostics.get(&uri) == Some(&diagnostics) {
                continue;
            }

            let params = lsp::PublishDiagnosticsParams {
                uri: document.uri.clone(),
                version: Some(document.version),
                diagnostics: diagnostics.clone(),
            };

            self.published_diagnostics.insert(uri, diagnostics);
            self.outbound
                .notify::<lsp::PublishDiagnosticsNotification>(params);
        }
    }

    fn load_programs(&mut self, uri: &Uri) -> Vec<Uri> {
        let programs = self.program_uris(uri);

        let roots: Vec<Uri> = std::iter::once(uri).chain(&programs).cloned().collect();

        self.load_all(&roots);

        programs
    }

    fn split_module_roots(&self, uri: &Uri, programs: Vec<Uri>) -> (Vec<Uri>, Vec<Uri>) {
        let entries = self
            .projects
            .select(uri)
            .map_or(&[][..], |project| &project.entries);

        Analyzer::split_module_roots(programs, entries)
    }

    /// Returns `false` if queued input interrupts the analysis.
    fn analyze_roots(&mut self, programs: &[Uri], modules: &[Uri]) -> bool {
        let programs = programs.iter().map(|root| (root, RootKind::Program));
        let modules = modules.iter().map(|root| (root, RootKind::Module));
        let analyzer = Analyzer::with_sidx(&self.workspace, &self.sidx);
        let outdated_roots: Vec<(Uri, RootKind)> = programs
            .chain(modules)
            .filter(|&(root, kind)| !self.diagnostic_cache.is_current(analyzer, root, kind))
            .map(|(root, kind)| (root.clone(), kind))
            .collect();

        if outdated_roots.is_empty() {
            return true;
        }

        if self.has_queued_input() {
            return false;
        }

        let input = &self.input;

        self.diagnostic_cache
            .update(analyzer, &outdated_roots, || input.has_read_ahead_input())
    }

    fn collect_diagnostics(
        &self,
        uri: &Uri,
        programs: &[Uri],
        modules: &[Uri],
    ) -> Vec<lsp::Diagnostic> {
        let analyzer = self.analyzer();
        let options = self.settings_for(uri).diagnostic_options();
        let mut diagnostics: Vec<lsp::Diagnostic> = options
            .apply(analyzer.all_root_diagnostics_from_cache(
                &self.diagnostic_cache,
                uri,
                programs,
                modules,
            ))
            .iter()
            .map(ToLsp::to_lsp)
            .collect();
        let omission_count: usize = analyzer
            .root_diagnostic_omissions_from_cache(&self.diagnostic_cache, uri, programs, modules)
            .iter()
            .filter(|(kind, _)| options.allows(*kind))
            .map(|&(_, count)| count as usize)
            .sum();

        if diagnostics.len() <= Diagnostic::FILE_LIMIT && omission_count == 0 {
            return diagnostics;
        }

        let visible_count = diagnostics.len().min(Diagnostic::FILE_LIMIT);
        let range = diagnostics
            .get(visible_count)
            .or(diagnostics.last())
            .map(|diagnostic| diagnostic.range)
            .unwrap_or_default();
        let count = diagnostics.len() - visible_count + omission_count;

        diagnostics.truncate(visible_count);
        diagnostics.push(DiagnosticOmission { range, count }.to_lsp());

        diagnostics
    }

    pub(in crate::server) fn program_uris(&self, uri: &Uri) -> Vec<Uri> {
        let analyzer = self.analyzer();
        let mut programs = analyzer.entry_uris(uri);
        let entries = self
            .projects
            .select(uri)
            .map_or(&[][..], |project| &project.entries);

        for entry in entries {
            if !programs.contains(entry)
                && analyzer
                    .import_closure(std::slice::from_ref(entry))
                    .contains(uri)
            {
                programs.push(entry.clone());
            }
        }

        programs
    }

    pub(in crate::server) fn clear_diagnostics(&mut self, document: &Uri, uri: lsp::Uri) {
        if self
            .published_diagnostics
            .remove(document)
            .is_some_and(|diagnostics| !diagnostics.is_empty())
        {
            self.outbound.notify::<lsp::PublishDiagnosticsNotification>(
                lsp::PublishDiagnosticsParams {
                    uri,
                    version: None,
                    diagnostics: Vec::new(),
                },
            );
        }
    }
}
