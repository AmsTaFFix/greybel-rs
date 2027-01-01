use std::sync::{Arc, Mutex, PoisonError, Weak};

use greybel_documents::{SourceFile, Uri};
use rustc_hash::FxHashMap;

use super::Analyzer;
use crate::analysis::Analysis;
use crate::database::{AnalysisSource, analyze_types};
use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::input_hash::InputHashSource;
use crate::model::DocumentIndex;
use crate::program::RootKind;
use crate::shared_program::SharedState;

/// Caches program diagnostics without types or symbols. Entries stay valid after files are released and read
/// again while their `program_hash` is unchanged.
#[derive(Debug, Default)]
pub struct DiagnosticCache {
    programs: FxHashMap<(SourceFile, RootKind), ProgramEntry>,
    pool: FxHashMap<SourceFile, Vec<Weak<FileDiagnosticEntry>>>,
}

#[derive(Debug)]
struct ProgramEntry {
    program_hash: u64,
    shared_state: Option<Arc<SharedState>>,
    files: Vec<(SourceFile, Arc<FileDiagnosticEntry>)>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct FileDiagnosticEntry {
    pub diagnostics: Vec<Diagnostic>,
    pub omissions: Vec<(DiagnosticKind, u32)>,
}

impl FileDiagnosticEntry {
    fn new(analysis: &Analysis, document: DocumentIndex) -> Self {
        Self {
            diagnostics: analysis.diagnostics(document).to_vec(),
            omissions: analysis.diagnostic_omissions(document).to_vec(),
        }
    }

    fn collect(analysis: Option<&Analysis>) -> Vec<(SourceFile, Self)> {
        analysis
            .into_iter()
            .flat_map(|analysis| {
                analysis
                    .documents()
                    .iter()
                    .zip(0..)
                    .filter(|&(&document, _)| analysis.document(document).is_some())
                    .map(move |(&document, index)| (document, Self::new(analysis, index)))
            })
            .collect()
    }
}

impl DiagnosticCache {
    /// Whether what the program of `root` reports on `uri` is up to date. Also `true` for a `root` that is not in the
    /// workspace.
    #[must_use]
    pub fn is_current(
        &self,
        analyzer: Analyzer<'_>,
        uri: &Uri,
        root: &Uri,
        kind: RootKind,
    ) -> bool {
        let Some(file) = analyzer.workspace.file(root) else {
            return true;
        };

        self.programs.get(&(file, kind)).is_some_and(|program| {
            let db = analyzer.workspace.db();

            program.program_hash == file.program_hash(db)
                && program.shared_state.as_ref().is_none_or(|state| {
                    analyzer
                        .workspace
                        .file(uri)
                        .is_some_and(|file| state.holds(db, file))
                })
        })
    }

    /// Analyzes `roots` on up to `thread_count` threads and returns whether `is_interrupted` let it finish. The
    /// diagnostics of those done until then are cached. `keeps_analyses` is for programs that requests will read too;
    /// without it an interruption also ends the analyses under way.
    pub fn update(
        &mut self,
        analyzer: Analyzer<'_>,
        roots: &[(Uri, RootKind)],
        thread_count: usize,
        keeps_analyses: bool,
        is_interrupted: impl Fn() -> bool + Sync,
    ) -> bool {
        let updates = Mutex::new(Vec::new());
        let roots: Vec<(SourceFile, RootKind)> = roots
            .iter()
            .filter_map(|(root, kind)| Some((analyzer.workspace.file(root)?, *kind)))
            .collect();

        analyzer.run_parallel(
            &roots,
            thread_count,
            &is_interrupted,
            |db, &(file, kind)| {
                let program_hash = file.program_hash(db);
                let shared_state = |analysis: Option<&Analysis>| match kind {
                    RootKind::Program => SharedState::of(db, file, analysis?),
                    RootKind::Module => None,
                };
                let (shared_state, files) = if file.text(db).is_none() {
                    (None, Vec::new())
                } else if keeps_analyses {
                    let analysis = match kind {
                        RootKind::Program => file.type_analysis(db),
                        RootKind::Module => file.module_analysis(db).as_ref(),
                    };

                    (
                        shared_state(analysis),
                        FileDiagnosticEntry::collect(analysis),
                    )
                } else {
                    let analysis = analyze_types(db, file, kind, &is_interrupted);

                    if analysis.is_none() && is_interrupted() {
                        return;
                    }

                    (
                        shared_state(analysis.as_ref()),
                        FileDiagnosticEntry::collect(analysis.as_ref()),
                    )
                };

                updates
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(((file, kind), program_hash, shared_state, files));
            },
        );

        let updates = updates.into_inner().unwrap_or_else(PoisonError::into_inner);
        let is_complete = updates.len() == roots.len();

        for (root, program_hash, shared_state, files) in updates {
            let files = files
                .into_iter()
                .map(|(document, entry)| (document, self.deduplicate(document, entry)))
                .collect();

            self.programs.insert(
                root,
                ProgramEntry {
                    program_hash,
                    shared_state,
                    files,
                },
            );
        }

        is_complete
    }

    pub fn prune(&mut self, analyzer: Analyzer<'_>) {
        let db = analyzer.workspace.db();

        self.programs
            .retain(|(root, _), _| analyzer.has_source(root.uri(db)));
        self.pool.retain(|_, candidates| {
            candidates.retain(|candidate| candidate.strong_count() > 0);

            !candidates.is_empty()
        });
    }

    fn deduplicate(
        &mut self,
        file: SourceFile,
        entry: FileDiagnosticEntry,
    ) -> Arc<FileDiagnosticEntry> {
        let candidates = self.pool.entry(file).or_default();

        if let Some(equal) = candidates
            .iter()
            .filter_map(Weak::upgrade)
            .find(|candidate| **candidate == entry)
        {
            return equal;
        }

        let entry = Arc::new(entry);

        candidates.retain(|candidate| candidate.strong_count() > 0);
        candidates.push(Arc::downgrade(&entry));

        entry
    }

    pub(super) fn find(
        &self,
        root: SourceFile,
        kind: RootKind,
        file: SourceFile,
    ) -> Option<&FileDiagnosticEntry> {
        self.programs
            .get(&(root, kind))?
            .files
            .iter()
            .find(|(candidate, _)| *candidate == file)
            .map(|(_, entry)| &**entry)
    }
}
