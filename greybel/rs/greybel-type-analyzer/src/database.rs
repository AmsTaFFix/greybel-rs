use greybel_documents::SourceFile;

use crate::analysis::Analysis;
use crate::annotation::CommentTable;
use crate::program::Program;

#[salsa::db]
pub trait Db: greybel_documents::Db {}

#[salsa::db]
#[derive(Default, Clone)]
pub struct Database {
    storage: salsa::Storage<Self>,
}

impl Database {
    #[must_use]
    pub fn with_events(callback: impl Fn(salsa::Event) + Send + Sync + 'static) -> Self {
        Self {
            storage: salsa::Storage::new(Some(Box::new(callback))),
        }
    }
}

#[salsa::db]
impl salsa::Database for Database {}

#[salsa::db]
impl greybel_documents::Db for Database {}

#[salsa::db]
impl Db for Database {}

pub trait Analyze {
    fn analysis(self, db: &dyn Db) -> &Option<Analysis>;
}

pub(crate) trait Annotate {
    fn comments(self, db: &dyn Db) -> &CommentTable;
}

#[salsa::tracked]
impl Annotate for SourceFile {
    #[salsa::tracked(returns(ref))]
    fn comments(self, db: &dyn Db) -> CommentTable {
        self.parse(db)
            .ast()
            .map(|ast| CommentTable::new(ast))
            .unwrap_or_default()
    }
}

#[salsa::tracked]
impl Analyze for SourceFile {
    // Unbounded by default: salsa only evicts a memo once its lru cap is hit, and
    // `did_close` re-reads the file into the workspace instead of removing the
    // `SourceFile` input, so the memo would otherwise survive every close. A session
    // that opens and closes files one at a time (lint sweeps, the editor's own churn)
    // measured ~19.7 MB per cached analysis; 32 bounds that to ~630 MB worst case while
    // still covering a typical LSP session's open-file count with headroom.
    #[salsa::tracked(returns(ref), lru = 32)]
    fn analysis(self, db: &dyn Db) -> Option<Analysis> {
        Program::new(db, self).analyze(db)
    }
}
