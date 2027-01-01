use greybel_documents::SourceFile;
use salsa::Database as _;

use crate::analysis::Analysis;
use crate::annotation::CommentTable;
use crate::program::{Program, RootKind};

#[salsa::db]
pub trait Db: greybel_documents::Db {}

#[salsa::db]
#[derive(Default, Clone)]
pub struct Database {
    storage: salsa::Storage<Self>,
}

impl Database {
    /// The most analyses to keep: each takes tens of megabytes in a large program.
    pub const ANALYSIS_LIMIT: usize = 32;

    #[must_use]
    pub fn with_events(callback: impl Fn(salsa::Event) + Send + Sync + 'static) -> Self {
        Self {
            storage: salsa::Storage::new(Some(Box::new(callback))),
        }
    }

    /// Keeps every syntax tree until the next `retain`. Otherwise each change of an input drops those beyond the last
    /// limit, which are few while a request loads its files.
    pub fn keep_syntax(&mut self) {
        SourceFile::set_parse_capacity(self, 0);
        comments::set_lru_capacity(self, 0);
    }

    /// Retains the syntax of `files` and the `analysis_capacity` most recently used analyses, and frees every other
    /// cached result, including those replaced in the current revision.
    pub fn retain(&mut self, files: &[SourceFile], analysis_capacity: usize) {
        let file_count = files.len().max(1);

        SourceFile::set_parse_capacity(self, file_count);
        comments::set_lru_capacity(self, file_count);
        analysis::set_lru_capacity(self, analysis_capacity.max(1));
        module_analysis::set_lru_capacity(self, analysis_capacity.max(1));

        for &file in files {
            file.parse(self);
            comments(self, file);
        }

        self.trigger_lru_eviction();
    }
}

#[salsa::db]
impl salsa::Database for Database {}

#[salsa::db]
impl greybel_documents::Db for Database {}

#[salsa::db]
impl Db for Database {}

pub trait AnalysisSource {
    fn analysis(self, db: &dyn Db) -> &Option<Analysis>;

    fn module_analysis(self, db: &dyn Db) -> &Option<Analysis>;
}

#[cfg(test)]
pub(crate) trait UncachedAnalysisSource {
    /// `analysis` without keeping it.
    fn uncached_analysis(self, db: &dyn Db) -> Option<Analysis>;
}

#[cfg(test)]
impl UncachedAnalysisSource for SourceFile {
    fn uncached_analysis(self, db: &dyn Db) -> Option<Analysis> {
        analyze(db, self)
    }
}

pub(crate) trait CommentSource {
    fn comments(self, db: &dyn Db) -> &CommentTable;
}

impl CommentSource for SourceFile {
    fn comments(self, db: &dyn Db) -> &CommentTable {
        comments(db, self)
    }
}

impl AnalysisSource for SourceFile {
    fn analysis(self, db: &dyn Db) -> &Option<Analysis> {
        analysis(db, self)
    }

    fn module_analysis(self, db: &dyn Db) -> &Option<Analysis> {
        module_analysis(db, self)
    }
}

#[salsa::tracked(returns(ref), lru = 0)]
fn comments(db: &dyn Db, file: SourceFile) -> CommentTable {
    file.parse(db)
        .ast()
        .map(|ast| CommentTable::new(ast))
        .unwrap_or_default()
}

#[salsa::tracked(returns(ref), lru = 0)]
fn analysis(db: &dyn Db, file: SourceFile) -> Option<Analysis> {
    analyze(db, file)
}

fn analyze(db: &dyn Db, file: SourceFile) -> Option<Analysis> {
    Program::new(db, file).analyze(db, RootKind::Program, &|| false)
}

#[salsa::tracked(returns(ref), lru = 0)]
fn module_analysis(db: &dyn Db, file: SourceFile) -> Option<Analysis> {
    Program::new(db, file).analyze(db, RootKind::Module, &|| false)
}
