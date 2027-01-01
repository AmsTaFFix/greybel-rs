use gen_lsp_types as lsp;
use greybel_documents::Uri;
use greybel_library::Library;
use greybel_type_analyzer::{
    Analyzer, Database, Diagnostic, DiagnosticKind, RootKind, SharedModules,
};

use crate::error::Result;
use crate::server::Server;
use crate::to_lsp::{DiagnosticOmission, ToLsp};

/// How the analysis of some programs for diagnostics ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnalysisOutcome {
    Complete,
    /// A message came in.
    Interrupted,
    /// Messages wait to be sent, which comes first.
    Postponed,
}

type Root = (Uri, RootKind);

/// With the counts of those omitted.
type FileDiagnostics = (Vec<Diagnostic>, Vec<(DiagnosticKind, u32)>);

impl Server {
    /// The number of programs whose diagnostics are published before those of the others: one for each thread.
    const FIRST_PROGRAM_COUNT: usize = 16;
    /// The number of programs between two checks for diagnostics that the published ones lack.
    const NEXT_PROGRAM_COUNT: usize = 64;

    /// Publishes the diagnostics of each open document from its smallest programs, then again when its other programs
    /// add some, and at last from all of them. Returns whether it stopped for its messages to be sent.
    pub(in crate::server) fn publish_diagnostics(&mut self) -> bool {
        let mut unfinished_documents = Vec::new();

        for uri in self.documents.uris() {
            if self.has_queued_input() {
                return false;
            }

            if self.fetch_handle.has_active_fetch(&uri) {
                continue;
            }

            if !self.settings.features.diagnostics || Library::is_module(&uri) {
                self.publish(&uri, Vec::new(), true);

                continue;
            }

            let programs = self.load_programs(&uri);

            if std::iter::once(&uri)
                .chain(&programs)
                .any(|program| self.fetch_handle.has_active_fetch(program))
            {
                continue;
            }

            let roots = self.split_module_roots(&uri, programs);

            let first_roots = self.first_roots(&roots);
            let queue = self.outdated_roots(&uri, &first_roots);

            match self.analyze_roots(&queue, roots.len(), Analyzer::parallelism()) {
                AnalysisOutcome::Complete => {}
                outcome => return outcome == AnalysisOutcome::Postponed,
            }

            if !self.publish_module(&uri, &roots, &first_roots)
                && !self.publish_current(&uri, &roots)
            {
                unfinished_documents.push((uri, roots, first_roots));
            }
        }

        if !unfinished_documents.is_empty() {
            if !self.outbound.is_empty() {
                return true;
            }

            let input = &self.input;

            if !SharedModules::update(&mut self.workspace, || input.has_read_ahead_input()) {
                return false;
            }
        }

        for (uri, roots, first_roots) in unfinished_documents {
            if self.publish_module(&uri, &roots, &first_roots) {
                continue;
            }

            loop {
                let mut queue = self.outdated_roots(&uri, &roots);

                self.analyzer().sort_by_size(&mut queue);
                queue.truncate(Self::NEXT_PROGRAM_COUNT);

                match self.analyze_roots(&queue, roots.len(), Analyzer::background_parallelism()) {
                    AnalysisOutcome::Complete => {}
                    outcome => return outcome == AnalysisOutcome::Postponed,
                }

                if self.publish_current(&uri, &roots) {
                    break;
                }
            }
        }

        false
    }

    /// The roots to analyze for the first publication.
    fn first_roots(&self, roots: &[Root]) -> Vec<Root> {
        let mut roots = roots.to_vec();

        if roots.len() > Self::FIRST_PROGRAM_COUNT {
            self.analyzer().sort_by_size(&mut roots);
            roots.truncate(Self::FIRST_PROGRAM_COUNT);
        }

        roots
    }

    /// Publishes all diagnostics of a module that the analysis of the shared modules holds, without the programs of
    /// `roots` after `first_roots`. Returns whether `uri` is one.
    fn publish_module(&mut self, uri: &Uri, roots: &[Root], first_roots: &[Root]) -> bool {
        let Some((diagnostics, omissions)) = self.module_diagnostics(uri, roots, first_roots)
        else {
            return false;
        };

        self.publish(uri, Self::limit_diagnostics(&diagnostics, &omissions), true);

        true
    }

    fn can_share(&self, uri: &Uri) -> bool {
        self.workspace
            .file(uri)
            .is_some_and(|file| SharedModules::can_hold(self.workspace.db(), file))
    }

    fn module_diagnostics(
        &self,
        uri: &Uri,
        roots: &[Root],
        first_roots: &[Root],
    ) -> Option<FileDiagnostics> {
        let (programs, modules) = Self::split_kinds(first_roots);

        if roots.len() == first_roots.len()
            || !modules.is_empty()
            || !self.outdated_roots(uri, first_roots).is_empty()
        {
            return None;
        }

        let diagnostics = self.analyzer().module_diagnostics_from_cache(
            &self.diagnostic_cache,
            uri,
            &programs,
        )?;

        Some(self.select_diagnostics(uri, diagnostics))
    }

    /// Publishes what the programs of `roots` analyzed so far report. Returns whether these are all of them.
    fn publish_current(&mut self, uri: &Uri, roots: &[Root]) -> bool {
        let current_roots = self.current_roots(uri, roots);
        let is_complete = current_roots.len() == roots.len();
        let (mut diagnostics, omissions) = self.collect_diagnostics(uri, &current_roots);

        // These can come from the programs, which the diagnostics of a module leave out.
        if !is_complete && self.can_share(uri) {
            diagnostics.retain(|diagnostic| diagnostic.kind != DiagnosticKind::CrossFileShadow);
        }

        self.publish(
            uri,
            Self::limit_diagnostics(&diagnostics, &omissions),
            is_complete,
        );

        is_complete
    }

    /// Without `is_complete`, `diagnostics` only replace those of an earlier version, or ones that lack some of them.
    fn publish(&mut self, uri: &Uri, diagnostics: Vec<lsp::Diagnostic>, is_complete: bool) {
        let Some(document) = self.documents.get(uri) else {
            return;
        };
        let version = document.version;
        let is_due = match self.published_diagnostics.get(uri) {
            None => true,
            Some((published_version, published)) => {
                let is_new_version = *published_version != version;
                let has_addition = diagnostics.iter().any(|diagnostic| {
                    !published.iter().any(|other| {
                        other.range == diagnostic.range && other.code == diagnostic.code
                    })
                });

                (is_new_version && self.client.diagnostic_versions)
                    || (*published != diagnostics
                        && (is_complete || is_new_version || has_addition))
            }
        };

        if is_due {
            self.outbound.notify::<lsp::PublishDiagnosticsNotification>(
                lsp::PublishDiagnosticsParams {
                    uri: document.uri.clone(),
                    version: Some(version),
                    diagnostics: diagnostics.clone(),
                },
            );
        }

        if is_due || is_complete {
            self.published_diagnostics
                .insert(uri.clone(), (version, diagnostics));
        }
    }

    fn load_programs(&mut self, uri: &Uri) -> Vec<Uri> {
        let programs = self.program_uris(uri);

        let roots: Vec<Uri> = std::iter::once(uri).chain(&programs).cloned().collect();

        self.load_all(&roots);

        programs
    }

    /// The diagnostics of `uri` from the programs analyzed for the published ones. If there are too few, from those of
    /// `Analyzer::type_program_uris`: each is one that an analysis of every program reports too.
    pub(in crate::server) fn diagnostics_to_fix(&mut self, uri: &Uri) -> Result<Vec<Diagnostic>> {
        let all_roots = self.split_module_roots(uri, self.program_uris(uri));

        if let Some((diagnostics, _)) =
            self.module_diagnostics(uri, &all_roots, &self.first_roots(&all_roots))
        {
            return Ok(diagnostics);
        }

        let mut roots = self.current_roots(uri, &all_roots);

        if roots.len() < all_roots.len().min(Self::FIRST_PROGRAM_COUNT) {
            roots = self.split_module_roots(uri, self.analyzer().type_program_uris(uri));

            let (input, request) = (&self.input, &self.current_request);

            self.diagnostic_cache.update(
                Analyzer::with_sidx(&self.workspace, &self.sidx),
                &roots,
                Analyzer::parallelism(),
                true,
                || {
                    request
                        .as_ref()
                        .is_some_and(|id| input.has_cancellation(id))
                },
            );
            self.check_cancellation()?;
        }

        let (diagnostics, _) = self.collect_diagnostics(uri, &roots);

        Ok(diagnostics)
    }

    fn split_module_roots(&self, uri: &Uri, programs: Vec<Uri>) -> Vec<Root> {
        let entries = self
            .projects
            .select(uri)
            .map_or(&[][..], |project| &project.entries);
        let (programs, modules) = Analyzer::split_module_roots(programs, entries);
        let programs = programs.into_iter().map(|root| (root, RootKind::Program));
        let modules = modules.into_iter().map(|root| (root, RootKind::Module));

        programs.chain(modules).collect()
    }

    fn split_kinds(roots: &[Root]) -> (Vec<Uri>, Vec<Uri>) {
        let of_kind = |kind: RootKind| {
            roots
                .iter()
                .filter(|(_, other)| *other == kind)
                .map(|(root, _)| root.clone())
                .collect()
        };

        (of_kind(RootKind::Program), of_kind(RootKind::Module))
    }

    fn current_roots(&self, uri: &Uri, roots: &[Root]) -> Vec<Root> {
        self.filter_roots(uri, roots, true)
    }

    fn outdated_roots(&self, uri: &Uri, roots: &[Root]) -> Vec<Root> {
        self.filter_roots(uri, roots, false)
    }

    fn filter_roots(&self, uri: &Uri, roots: &[Root], is_current: bool) -> Vec<Root> {
        roots
            .iter()
            .filter(|(root, kind)| {
                self.diagnostic_cache
                    .is_current(self.analyzer(), uri, root, *kind)
                    == is_current
            })
            .cloned()
            .collect()
    }

    /// Analyzes `roots`, which are among the `total_count` programs of a document.
    fn analyze_roots(
        &mut self,
        roots: &[Root],
        total_count: usize,
        thread_count: usize,
    ) -> AnalysisOutcome {
        if roots.is_empty() {
            return AnalysisOutcome::Complete;
        }

        if self.has_queued_input() {
            return AnalysisOutcome::Interrupted;
        }

        if !self.outbound.is_empty() {
            return AnalysisOutcome::Postponed;
        }

        let input = &self.input;
        let is_complete = self.diagnostic_cache.update(
            Analyzer::with_sidx(&self.workspace, &self.sidx),
            roots,
            thread_count,
            total_count <= Database::ANALYSIS_LIMIT,
            || input.has_read_ahead_input(),
        );

        if is_complete {
            AnalysisOutcome::Complete
        } else {
            AnalysisOutcome::Interrupted
        }
    }

    fn collect_diagnostics(&self, uri: &Uri, roots: &[Root]) -> FileDiagnostics {
        let (programs, modules) = Self::split_kinds(roots);
        let (analyzer, cache) = (self.analyzer(), &self.diagnostic_cache);

        self.select_diagnostics(
            uri,
            (
                analyzer.all_root_diagnostics_from_cache(cache, uri, &programs, &modules),
                analyzer.root_diagnostic_omissions_from_cache(cache, uri, &programs, &modules),
            ),
        )
    }

    fn select_diagnostics(
        &self,
        uri: &Uri,
        (diagnostics, mut omissions): FileDiagnostics,
    ) -> FileDiagnostics {
        let options = self.settings_for(uri).diagnostic_options();

        omissions.retain(|&(kind, _)| options.allows(kind));

        (options.apply(diagnostics), omissions)
    }

    fn limit_diagnostics(
        diagnostics: &[Diagnostic],
        omissions: &[(DiagnosticKind, u32)],
    ) -> Vec<lsp::Diagnostic> {
        let mut diagnostics: Vec<lsp::Diagnostic> = diagnostics.iter().map(ToLsp::to_lsp).collect();
        let omission_count: usize = omissions.iter().map(|&(_, count)| count as usize).sum();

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
            .is_some_and(|(_, diagnostics)| !diagnostics.is_empty())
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
