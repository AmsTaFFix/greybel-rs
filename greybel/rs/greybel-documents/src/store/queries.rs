use greybel_core::ParserOptions;

use super::{Db, ParseResult, SourceFile};
use crate::import::{ImportContainer, ImportKind};
use crate::options::DocumentOptions;

impl SourceFile {
    /// Preserves comments for formatting; the result is not cached.
    pub fn parse_with_comments(self, db: &dyn Db) -> ParseResult {
        let text = self.text(db).clone().unwrap_or_default();
        let options = self.project(db).options(db);
        let options = DocumentOptions {
            parser: ParserOptions {
                preserve_comments: true,
                ..options.parser.clone()
            },
            ..options.clone()
        };

        ParseResult::new(&self.uri(db).label(), &text, &options)
    }

    pub fn parse(self, db: &dyn Db) -> &ParseResult {
        parse(db, self)
    }

    /// Bounds the cached syntax trees to the `capacity` most recently parsed files once the database evicts.
    pub fn set_parse_capacity(db: &mut dyn Db, capacity: usize) {
        parse::set_lru_capacity(db, capacity);
    }
}

#[salsa::tracked(returns(ref), no_eq, lru = 0)]
fn parse(db: &dyn Db, file: SourceFile) -> ParseResult {
    let text = file.text(db).clone().unwrap_or_default();

    ParseResult::new(&file.uri(db).label(), &text, file.project(db).options(db))
}

#[salsa::tracked]
impl SourceFile {
    #[salsa::tracked(returns(ref))]
    pub fn imports(self, db: &dyn Db) -> ImportContainer {
        let native_imports = self.project(db).options(db).native_imports;

        self.parse(db)
            .ast()
            .map(|ast| ImportContainer::from_ast(ast, native_imports))
            .unwrap_or_default()
    }

    #[salsa::tracked(returns(ref))]
    pub fn resolved_imports(self, db: &dyn Db) -> Vec<(ImportKind, SourceFile)> {
        let links = self.links(db);

        self.imports(db)
            .iter()
            .filter_map(|import| Some((import.kind, *links.get(&import.target)?)))
            .collect()
    }
}
