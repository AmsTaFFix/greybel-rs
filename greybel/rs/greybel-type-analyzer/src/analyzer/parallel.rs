use std::num::NonZero;
use std::sync::atomic::{AtomicUsize, Ordering};

use greybel_documents::{SourceFile, Uri};

use super::Analyzer;
use crate::database::{AnalysisSource, CommentSource, Database};

impl Analyzer<'_> {
    /// Each program under analysis takes some tens of megabytes on top of its result.
    const MAX_PARALLELISM: usize = 16;

    /// That of a main thread on Linux and macOS: deep code recurses deeply.
    const STACK_SIZE: usize = 8 * 1024 * 1024;

    /// Analyzes the programs of `uris` on several threads until `is_cancelled`, so that later calls find them cached.
    pub fn analyze_programs(&self, uris: &[Uri], is_cancelled: impl Fn() -> bool + Sync) {
        self.run_parallel(&self.resident_files(uris), is_cancelled, |db, file| {
            let _ = file.analysis(db);
        });
    }

    pub(crate) fn analyze_files(&self, files: &[SourceFile]) {
        self.run_parallel(
            files,
            || false,
            |db, file| {
                if file.text(db).is_some() {
                    let _ = file.analysis(db);
                }
            },
        );
    }

    /// Parses `uris` on several threads, so that later calls find the syntax trees cached.
    pub fn parse_files(&self, uris: &[Uri]) {
        self.run_parallel(
            &self.resident_files(uris),
            || false,
            |db, file| {
                let _ = file.imports(db);
                let _ = file.comments(db);
            },
        );
    }

    fn resident_files(&self, uris: &[Uri]) -> Vec<SourceFile> {
        uris.iter()
            .filter_map(|uri| self.workspace.file(uri))
            .filter(|file| file.text(self.workspace.db()).is_some())
            .collect()
    }

    /// Runs `task` for the items on several threads, each on the first that is free, until `is_cancelled`.
    pub(super) fn run_parallel<T: Sync>(
        &self,
        items: &[T],
        is_cancelled: impl Fn() -> bool + Sync,
        task: impl Fn(&Database, &T) + Sync,
    ) {
        let next = AtomicUsize::new(0);
        let run = |db: &Database| {
            while !is_cancelled()
                && let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed))
            {
                task(db, item);
            }
        };
        let thread_count = std::thread::available_parallelism()
            .map_or(1, NonZero::get)
            .min(Self::MAX_PARALLELISM)
            .min(items.len());

        std::thread::scope(|scope| {
            for _ in 1..thread_count {
                let db = self.workspace.db().clone();
                let run = &run;

                // The other threads do the work of one that does not start.
                let _ = std::thread::Builder::new()
                    .stack_size(Self::STACK_SIZE)
                    .spawn_scoped(scope, move || run(&db));
            }

            run(self.workspace.db());
        });
    }
}
