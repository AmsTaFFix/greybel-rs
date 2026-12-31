use gen_lsp_types as lsp;
use greybel_documents::Uri;
use greybel_library::Library;
use greybel_type_analyzer::{Analyzer, Diagnostic};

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

            let Some(document) = self.documents.get(&uri) else {
                continue;
            };
            let diagnostics = if can_report {
                self.collect_diagnostics(&uri, &programs)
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

        for program in std::iter::once(uri).chain(&programs) {
            if !self.fetch_handle.has_active_fetch(program) {
                self.load(program);
            }
        }

        programs
    }

    fn collect_diagnostics(&self, uri: &Uri, programs: &[Uri]) -> Vec<lsp::Diagnostic> {
        let analyzer = self.analyzer();
        let options = self.settings_for(uri).diagnostic_options();
        let entries = self
            .projects
            .select(uri)
            .map_or(&[][..], |project| &project.entries);
        let (programs, modules) = Analyzer::split_module_roots(programs.to_vec(), entries);
        let mut diagnostics: Vec<lsp::Diagnostic> = options
            .apply(analyzer.all_root_diagnostics(uri, &programs, &modules))
            .iter()
            .map(ToLsp::to_lsp)
            .collect();
        let omission_count: usize = analyzer
            .root_diagnostic_omissions(uri, &programs, &modules)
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
