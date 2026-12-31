use std::sync::{Arc, Weak};

use greybel_documents::{SourceFile, Uri};
use rustc_hash::FxHashMap;

use super::Analyzer;
use crate::analysis::Analysis;
use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::input_hash::InputHashSource;
use crate::model::DocumentIndex;
use crate::program::RootKind;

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
}

impl DiagnosticCache {
    /// Also `true` for a `root` that is not in the workspace.
    #[must_use]
    pub fn is_current(&self, analyzer: Analyzer<'_>, root: &Uri, kind: RootKind) -> bool {
        let Some(file) = analyzer.workspace.file(root) else {
            return true;
        };

        self.programs.get(&(file, kind)).is_some_and(|program| {
            program.program_hash == file.program_hash(analyzer.workspace.db())
        })
    }

    pub fn update(&mut self, analyzer: Analyzer<'_>, root: &Uri, kind: RootKind) {
        let Some(file) = analyzer.workspace.file(root) else {
            return;
        };
        let analysis = match kind {
            RootKind::Program => analyzer.file_analysis(file),
            RootKind::Module => analyzer.module_file_analysis(file),
        };
        let files = analysis
            .into_iter()
            .flat_map(|analysis| {
                analysis
                    .documents()
                    .iter()
                    .zip(0..)
                    .map(move |(&document, index)| {
                        (document, FileDiagnosticEntry::new(analysis, index))
                    })
            })
            .map(|(document, entry)| (document, self.deduplicate(document, entry)))
            .collect();

        self.programs.insert(
            (file, kind),
            ProgramEntry {
                program_hash: file.program_hash(analyzer.workspace.db()),
                files,
            },
        );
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
