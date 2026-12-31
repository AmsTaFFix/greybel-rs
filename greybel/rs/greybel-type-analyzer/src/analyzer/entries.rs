use greybel_documents::{ImportKind, SourceFile, Uri};

use super::Analyzer;
use crate::analysis::Analysis;
use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::model::DocumentIndex;

impl<'w> Analyzer<'w> {
    #[must_use]
    pub fn entry_uris(&self, uri: &Uri) -> Vec<Uri> {
        if !self.contains(uri) {
            return Vec::new();
        }

        self.entries_of(uri)
    }

    fn entries_of(self, uri: &Uri) -> Vec<Uri> {
        let importers = self.importers(ImportKind::runs_code);
        let mut uri_queue = vec![uri.clone()];
        let mut next = 0;

        while let Some(current) = uri_queue.get(next).cloned() {
            next += 1;
            for runner in importers.get(&current).into_iter().flatten() {
                if !uri_queue.contains(runner) {
                    uri_queue.push(runner.clone());
                }
            }
        }

        let mut entries: Vec<Uri> = uri_queue
            .into_iter()
            .filter(|candidate| !importers.contains_key(candidate))
            .collect();

        if entries.is_empty() {
            entries.push(uri.clone());
        }

        entries.sort();

        entries
    }

    pub(super) fn entry_files(self, file: SourceFile) -> Vec<SourceFile> {
        let entries: Vec<SourceFile> = self
            .entries_of(file.uri(self.workspace.db()))
            .iter()
            .filter_map(|entry| self.workspace.file(entry))
            .collect();

        if entries.is_empty() {
            return vec![file];
        }

        entries
    }

    pub(crate) fn entry_analyses(
        self,
        file: SourceFile,
    ) -> Vec<(SourceFile, &'w Analysis, DocumentIndex)> {
        self.program_analyses(file, self.entry_files(file))
    }

    fn program_analyses(
        self,
        file: SourceFile,
        programs: Vec<SourceFile>,
    ) -> Vec<(SourceFile, &'w Analysis, DocumentIndex)> {
        self.root_analyses(file, programs, Vec::new())
    }

    fn root_analyses(
        self,
        file: SourceFile,
        programs: Vec<SourceFile>,
        modules: Vec<SourceFile>,
    ) -> Vec<(SourceFile, &'w Analysis, DocumentIndex)> {
        let roots = programs
            .into_iter()
            .map(|root| (root, self.file_analysis(root)))
            .chain(
                modules
                    .into_iter()
                    .map(|root| (root, self.module_file_analysis(root))),
            );
        let analyses: Vec<(SourceFile, &'w Analysis, DocumentIndex)> = roots
            .filter_map(|(root, analysis)| {
                let analysis = analysis?;

                Some((root, analysis, analysis.document(file)?))
            })
            .collect();

        if analyses.is_empty() {
            return self
                .file_analysis(file)
                .map(|analysis| (file, analysis, 0))
                .into_iter()
                .collect();
        }

        analyses
    }

    fn collect_files(self, uris: &[Uri]) -> Vec<SourceFile> {
        uris.iter()
            .filter_map(|uri| self.workspace.file(uri))
            .collect()
    }

    pub(crate) fn describe_programs(self, entries: &[SourceFile]) -> String {
        let db = self.workspace.db();
        let labels: Vec<String> = entries.iter().map(|entry| entry.uri(db).label()).collect();

        format!("(when run from {})", labels.join(", "))
    }

    #[must_use]
    pub fn program_diagnostic_omissions(
        &self,
        uri: &Uri,
        programs: &[Uri],
    ) -> Vec<(DiagnosticKind, u32)> {
        self.root_diagnostic_omissions(uri, programs, &[])
    }

    #[must_use]
    pub fn root_diagnostic_omissions(
        &self,
        uri: &Uri,
        programs: &[Uri],
        modules: &[Uri],
    ) -> Vec<(DiagnosticKind, u32)> {
        let Some(file) = self.workspace.file(uri) else {
            return Vec::new();
        };
        let mut counts: Vec<(DiagnosticKind, u32)> = Vec::new();
        let analyses = self.root_analyses(
            file,
            self.collect_files(programs),
            self.collect_files(modules),
        );

        for (_, analysis, document) in analyses {
            for &(kind, count) in analysis.diagnostic_omissions(document) {
                match counts
                    .iter_mut()
                    .find(|(entry_kind, _)| *entry_kind == kind)
                {
                    Some((_, total)) => *total = (*total).max(count),
                    None => counts.push((kind, count)),
                }
            }
        }

        counts
    }

    pub(super) fn entry_diagnostics(
        self,
        file: SourceFile,
        programs: Option<(&[Uri], &[Uri])>,
    ) -> Vec<Diagnostic> {
        let entries = match programs {
            Some((programs, modules)) => self.root_analyses(
                file,
                self.collect_files(programs),
                self.collect_files(modules),
            ),
            None => self.entry_analyses(file),
        };
        let mut grouped_diagnostics: Vec<(Diagnostic, Vec<SourceFile>)> = Vec::new();

        for &(entry, analysis, document) in &entries {
            for diagnostic in analysis.diagnostics(document) {
                match grouped_diagnostics
                    .iter_mut()
                    .find(|(it, _)| it == diagnostic)
                {
                    Some((_, reporters)) => reporters.push(entry),
                    None => grouped_diagnostics.push((diagnostic.clone(), vec![entry])),
                }
            }
        }

        let mut diagnostics: Vec<Diagnostic> = grouped_diagnostics
            .into_iter()
            .map(|(mut diagnostic, reporters)| {
                if reporters.len() < entries.len() {
                    diagnostic.message = format!(
                        "{} {}",
                        diagnostic.message,
                        self.describe_programs(&reporters)
                    );
                }

                diagnostic
            })
            .collect();

        Diagnostic::sort(&mut diagnostics);

        diagnostics
    }
}
