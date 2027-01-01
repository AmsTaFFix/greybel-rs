use greybel_documents::{ImportKind, SourceFile, Uri};
use rustc_hash::FxHashSet;

use super::{Analyzer, DiagnosticCache};
use crate::analysis::Analysis;
use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::model::DocumentIndex;
use crate::program::RootKind;
use crate::shared_program::SharedProgram;

/// `(root, diagnostics, omission counts)` for one file.
type RootDiagnosticEntry<'a> = (SourceFile, &'a [Diagnostic], &'a [(DiagnosticKind, u32)]);

/// The diagnostics on a file and the counts of those omitted.
type FileDiagnostics = (Vec<Diagnostic>, Vec<(DiagnosticKind, u32)>);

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
        let mut uri_queue = vec![uri];
        let mut known_uris: FxHashSet<&Uri> = FxHashSet::from_iter([uri]);
        let mut next = 0;

        while let Some(&current) = uri_queue.get(next) {
            next += 1;
            for runner in importers.get(current).into_iter().flatten() {
                if known_uris.insert(runner) {
                    uri_queue.push(runner);
                }
            }
        }

        let mut entries: Vec<Uri> = uri_queue
            .into_iter()
            .filter(|candidate| !importers.contains_key(candidate))
            .cloned()
            .collect();

        if entries.is_empty() {
            entries.push(uri.clone());
        }

        entries.sort();

        entries
    }

    pub(crate) fn entry_files(self, file: SourceFile) -> Vec<SourceFile> {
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

    pub(super) fn root_analyses(
        self,
        file: SourceFile,
        programs: Vec<SourceFile>,
        modules: Vec<SourceFile>,
    ) -> Vec<(SourceFile, &'w Analysis, DocumentIndex)> {
        let roots = programs
            .into_iter()
            .map(|root| (root, self.type_analysis(root)))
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
                .type_analysis(file)
                .and_then(|analysis| Some((file, analysis, analysis.document(file)?)))
                .into_iter()
                .collect();
        }

        analyses
    }

    pub(super) fn collect_files(self, uris: &[Uri]) -> Vec<SourceFile> {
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
        let analyses = self.root_analyses(
            file,
            self.collect_files(programs),
            self.collect_files(modules),
        );

        Self::merge_omissions(
            analyses
                .iter()
                .map(|(_, analysis, document)| analysis.diagnostic_omissions(*document)),
        )
    }

    /// `root_diagnostic_omissions` read from `cache`; roots without an entry for `uri` are skipped, or `uri` is
    /// analyzed alone if none match.
    #[must_use]
    pub fn root_diagnostic_omissions_from_cache(
        &self,
        cache: &DiagnosticCache,
        uri: &Uri,
        programs: &[Uri],
        modules: &[Uri],
    ) -> Vec<(DiagnosticKind, u32)> {
        let Some(file) = self.workspace.file(uri) else {
            return Vec::new();
        };

        Self::merge_omissions(
            self.root_diagnostic_entries(cache, file, programs, modules)
                .into_iter()
                .map(|(_, _, omissions)| omissions),
        )
    }

    fn merge_omissions<'a>(
        omissions: impl Iterator<Item = &'a [(DiagnosticKind, u32)]>,
    ) -> Vec<(DiagnosticKind, u32)> {
        let mut counts: Vec<(DiagnosticKind, u32)> = Vec::new();

        for &(kind, count) in omissions.flatten() {
            match counts
                .iter_mut()
                .find(|(entry_kind, _)| *entry_kind == kind)
            {
                Some((_, total)) => *total = (*total).max(count),
                None => counts.push((kind, count)),
            }
        }

        counts
    }

    /// The diagnostics on a module of `SharedModules`, and the counts of those omitted: what its analysis with the other
    /// modules reports, then what only some of `programs` report, read from `cache`. A parameter without a type can get
    /// one there. The variables of a program that the module shadows are the program's concern.
    ///
    /// `None` for any other file, and if `programs` define each thing that the module itself lacks: then all programs
    /// of the module have to be asked.
    #[must_use]
    pub fn module_diagnostics_from_cache(
        &self,
        cache: &DiagnosticCache,
        uri: &Uri,
        programs: &[Uri],
    ) -> Option<FileDiagnostics> {
        let file = self.workspace.file(uri)?;
        let analysis = SharedProgram::module_analysis(self.workspace.db(), file)?;
        let document = analysis.document(file)?;
        let reports = analysis.diagnostics(document);
        let entries: Vec<RootDiagnosticEntry<'_>> = self
            .collect_files(programs)
            .into_iter()
            .filter_map(|root| {
                let entry = cache.find(root, RootKind::Program, file)?;

                Some((root, &entry.diagnostics[..], &entry.omissions[..]))
            })
            .collect();
        let has_report = |reports: &[Diagnostic], diagnostic: &Diagnostic| {
            reports
                .iter()
                .any(|other| (other.kind, other.range) == (diagnostic.kind, diagnostic.range))
        };
        let can_programs_resolve = |diagnostic: &Diagnostic| {
            matches!(
                diagnostic.kind,
                DiagnosticKind::UnresolvedReference | DiagnosticKind::UnknownMember
            )
        };

        if reports.iter().any(|report| {
            can_programs_resolve(report)
                && !entries
                    .iter()
                    .any(|(_, diagnostics, _)| has_report(diagnostics, report))
        }) {
            return None;
        }

        let additions: Vec<(SourceFile, Vec<Diagnostic>)> = entries
            .iter()
            .map(|&(root, diagnostics, _)| {
                let additions = diagnostics
                    .iter()
                    .filter(|diagnostic| {
                        diagnostic.kind != DiagnosticKind::CrossFileShadow
                            && !has_report(reports, diagnostic)
                    })
                    .cloned()
                    .collect();

                (root, additions)
            })
            .collect();
        // The module itself lacks them, so that their messages name the programs.
        let additions: Vec<RootDiagnosticEntry<'_>> = std::iter::once((file, &[][..], &[][..]))
            .chain(
                additions
                    .iter()
                    .map(|(root, additions)| (*root, &additions[..], &[][..])),
            )
            .collect();
        let diagnostics = self.collect_diagnostics(uri, |_| {
            let mut diagnostics = reports.to_vec();

            diagnostics.extend(self.merge_root_diagnostics(&additions));
            Diagnostic::sort(&mut diagnostics);

            diagnostics
        });
        let omissions = Self::merge_omissions(
            entries
                .iter()
                .map(|&(_, _, omissions)| omissions)
                .chain([analysis.diagnostic_omissions(document)]),
        );

        Some((diagnostics, omissions))
    }

    pub(super) fn root_diagnostic_entries<'a>(
        self,
        cache: &'a DiagnosticCache,
        file: SourceFile,
        programs: &[Uri],
        modules: &[Uri],
    ) -> Vec<RootDiagnosticEntry<'a>>
    where
        'w: 'a,
    {
        let programs = self.collect_files(programs).into_iter();
        let modules = self.collect_files(modules).into_iter();
        let entries: Vec<RootDiagnosticEntry<'a>> = programs
            .map(|root| (root, RootKind::Program))
            .chain(modules.map(|root| (root, RootKind::Module)))
            .filter_map(|(root, kind)| {
                let entry = cache.find(root, kind, file)?;

                Some((root, &entry.diagnostics[..], &entry.omissions[..]))
            })
            .collect();

        if entries.is_empty() {
            return Self::diagnostic_entries(&self.root_analyses(file, Vec::new(), Vec::new()));
        }

        entries
    }

    fn diagnostic_entries(
        analyses: &[(SourceFile, &'w Analysis, DocumentIndex)],
    ) -> Vec<RootDiagnosticEntry<'w>> {
        analyses
            .iter()
            .map(|&(root, analysis, document)| {
                (
                    root,
                    analysis.diagnostics(document),
                    analysis.diagnostic_omissions(document),
                )
            })
            .collect()
    }

    pub(super) fn merge_diagnostics(
        self,
        analyses: &[(SourceFile, &'w Analysis, DocumentIndex)],
    ) -> Vec<Diagnostic> {
        self.merge_root_diagnostics(&Self::diagnostic_entries(analyses))
    }

    pub(super) fn merge_root_diagnostics(
        self,
        entries: &[RootDiagnosticEntry<'_>],
    ) -> Vec<Diagnostic> {
        let mut grouped_diagnostics: Vec<(Diagnostic, Vec<SourceFile>)> = Vec::new();

        for &(root, diagnostics, _) in entries {
            for diagnostic in diagnostics {
                match grouped_diagnostics
                    .iter_mut()
                    .find(|(it, _)| it == diagnostic)
                {
                    Some((_, reporters)) => reporters.push(root),
                    None => grouped_diagnostics.push((diagnostic.clone(), vec![root])),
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
