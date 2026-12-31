use std::hash::{DefaultHasher, Hash, Hasher};

use greybel_documents::{Project, SourceFile};

use crate::database::Db;
use crate::program::Program;

pub(crate) trait InputHashSource {
    /// Hash of the file's text, options and resolved import links.
    fn input_hash(self, db: &dyn Db) -> u64;

    /// Hash of the input hashes of every document in the program rooted at this file.
    fn program_hash(self, db: &dyn Db) -> u64;
}

impl InputHashSource for SourceFile {
    fn input_hash(self, db: &dyn Db) -> u64 {
        input_hash(db, self)
    }

    fn program_hash(self, db: &dyn Db) -> u64 {
        program_hash(db, self)
    }
}

#[salsa::tracked(returns(copy))]
fn options_hash(db: &dyn Db, project: Project) -> u64 {
    let mut hasher = DefaultHasher::new();

    project.options(db).hash(&mut hasher);

    hasher.finish()
}

#[salsa::tracked(returns(copy))]
fn input_hash(db: &dyn Db, file: SourceFile) -> u64 {
    let mut hasher = DefaultHasher::new();
    let links = file.links(db);

    file.text(db).hash(&mut hasher);
    options_hash(db, *file.project(db)).hash(&mut hasher);

    for import in file.imports(db).iter() {
        let target = links.get(&import.target).copied();
        let is_resident = target.is_some_and(|target| target.text(db).is_some());

        (target, is_resident).hash(&mut hasher);
    }

    hasher.finish()
}

#[salsa::tracked(returns(copy))]
fn program_hash(db: &dyn Db, root: SourceFile) -> u64 {
    Program::new(db, root).program_hash(db)
}
