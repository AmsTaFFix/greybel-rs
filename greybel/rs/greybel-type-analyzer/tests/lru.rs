//! The `analysis` query is bounded with `lru = N` (`src/database.rs`) so that a session
//! which keeps opening new files, never revisiting old ones, does not keep every memo
//! alive forever. Without a cap, `did_close` re-reading the file into the workspace
//! instead of dropping its `SourceFile` input means the memo would survive the close too.

use std::sync::{Arc, Mutex};

use greybel_type_analyzer::{Analyzer, Database, Dialect, Uri, Workspace};
use salsa::{Database as _, EventKind};

/// Counts `DidDiscard` events (salsa's lru eviction signal) for the `analysis` query.
fn discards() -> (Database, Arc<Mutex<u32>>) {
    let count = Arc::new(Mutex::new(0));
    let sink = Arc::clone(&count);
    let db = Database::with_events(move |event| {
        if let EventKind::DidDiscard { .. } = event.kind {
            *sink.lock().expect("unpoisoned") += 1;
        }
    });

    (db, count)
}

#[test]
fn analysis_is_evicted_once_more_roots_are_analysed_than_the_lru_cap() {
    let (db, discard_count) = discards();
    let mut workspace = Workspace::with_database(db, Analyzer::document_options(Dialect::Greybel));

    // One more root than the `lru = 32` cap on `SourceFile::analysis`, each independent
    // so every one of them is its own analysis root and gets its own memo.
    let paths: Vec<String> = (0..40).map(|index| format!("/root_{index}.src")).collect();

    for (index, path) in paths.iter().enumerate() {
        let uri = Uri::memory(path);

        workspace.set_file(&uri, format!("x = {index}\n"));

        let analysis = Analyzer::new(&workspace)
            .analysis(&uri)
            .unwrap_or_else(|| panic!("{path} analyses"));

        assert!(
            analysis.global_type("x").is_some(),
            "{path} has a global `x`"
        );
    }

    assert!(
        *discard_count.lock().expect("unpoisoned") > 0,
        "expected salsa to discard at least one memo past the lru cap, discarded 0 of 40 roots"
    );
}

#[test]
fn analysis_stays_correct_for_a_root_recomputed_after_eviction() {
    let (db, _discard_count) = discards();
    let mut workspace = Workspace::with_database(db, Analyzer::document_options(Dialect::Greybel));
    let first = Uri::memory("/first.src");

    workspace.set_file(&first, "x = 1\n");
    assert!(
        Analyzer::new(&workspace)
            .analysis(&first)
            .is_some_and(|analysis| analysis.global_type("x").is_some())
    );

    // Analyse enough other roots to push `first`'s memo out of the `lru = 32` cap.
    for index in 0..40 {
        let uri = Uri::memory(format!("/other_{index}.src"));

        workspace.set_file(&uri, format!("y = {index}\n"));
        Analyzer::new(&workspace).analysis(&uri);
    }

    // A fresh request for `first` must recompute rather than return a stale or missing memo.
    let analysis = Analyzer::new(&workspace)
        .analysis(&first)
        .expect("first.src still analyses after its memo was evicted");

    assert!(analysis.global_type("x").is_some());
}
