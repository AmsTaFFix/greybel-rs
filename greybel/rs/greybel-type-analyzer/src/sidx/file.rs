use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use greybel_core::{Ast, Range};
use greybel_documents::{
    DocumentOptions, ImportContainer, ImportKind, ParseResult, SourceFile, Uri,
};

use crate::annotation::CommentTable;
use crate::database::{CommentSource, Db};
use crate::ide::{DocumentSymbol, SymbolKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileIndex {
    imports: Vec<(ImportKind, Uri)>,
    symbols: Vec<SymbolEntry>,
    text_hash: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SymbolEntry {
    pub(crate) name: Box<str>,
    pub(crate) kind: SymbolKind,
    pub(crate) selection_range: Range,
    pub(crate) container: Option<u32>,
}

/// The index of a file before its import paths are resolved to files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnresolvedFileIndex {
    imports: Vec<(ImportKind, String)>,
    symbols: Vec<SymbolEntry>,
    text_hash: u64,
}

impl UnresolvedFileIndex {
    #[must_use]
    pub fn new(uri: &Uri, text: &str, options: &DocumentOptions) -> Self {
        let text: Arc<str> = text.into();
        let parse = ParseResult::new(&uri.label(), &text, options);

        match parse.ast() {
            Some(ast) => Self::from_ast(
                ast,
                &CommentTable::new(ast),
                &ImportContainer::from_ast(ast, options.native_imports),
                &text,
            ),
            None => Self::empty(&text),
        }
    }

    #[must_use]
    pub fn resolve(self, resolve: impl Fn(&str) -> Uri) -> FileIndex {
        FileIndex {
            imports: self
                .imports
                .into_iter()
                .map(|(kind, target)| (kind, resolve(&target)))
                .collect(),
            symbols: self.symbols,
            text_hash: Some(self.text_hash),
        }
    }

    fn empty(text: &str) -> Self {
        Self {
            imports: Vec::new(),
            symbols: Vec::new(),
            text_hash: FileIndex::hash(text),
        }
    }

    fn from_ast(ast: &Ast, comments: &CommentTable, imports: &ImportContainer, text: &str) -> Self {
        let mut symbols = Vec::new();

        FileIndex::flatten(
            DocumentSymbol::from_ast_with_types(ast, comments),
            None,
            &mut symbols,
        );
        symbols.shrink_to_fit();

        Self {
            imports: imports
                .iter()
                .map(|import| (import.kind, import.target.clone()))
                .collect(),
            symbols,
            text_hash: FileIndex::hash(text),
        }
    }
}

impl FileIndex {
    #[must_use]
    pub fn new(
        uri: &Uri,
        text: &str,
        options: &DocumentOptions,
        resolve: impl Fn(&str) -> Uri,
    ) -> Self {
        UnresolvedFileIndex::new(uri, text, options).resolve(resolve)
    }

    #[must_use]
    pub fn from_file(db: &dyn Db, file: SourceFile, resolve: impl Fn(&str) -> Uri) -> Self {
        let text = file.text(db).clone().unwrap_or_default();
        let index = match file.parse(db).ast() {
            Some(ast) => {
                UnresolvedFileIndex::from_ast(ast, file.comments(db), file.imports(db), &text)
            }
            None => UnresolvedFileIndex::empty(&text),
        };

        index.resolve(resolve)
    }

    fn flatten(
        symbols: Vec<DocumentSymbol>,
        container: Option<u32>,
        flat_symbols: &mut Vec<SymbolEntry>,
    ) {
        for symbol in symbols {
            let index = u32::try_from(flat_symbols.len()).expect("fewer than 2^32 symbols");

            flat_symbols.push(SymbolEntry {
                name: symbol.name.into_boxed_str(),
                kind: symbol.kind,
                selection_range: symbol.selection_range,
                container,
            });
            Self::flatten(symbol.children, Some(index), flat_symbols);
        }
    }

    fn hash(text: &str) -> u64 {
        let mut hasher = DefaultHasher::new();

        text.hash(&mut hasher);

        hasher.finish()
    }

    #[must_use]
    pub fn matches_text(&self, text: &str) -> bool {
        self.text_hash == Some(Self::hash(text))
    }

    pub(crate) fn imports(&self) -> &[(ImportKind, Uri)] {
        &self.imports
    }

    pub(crate) fn symbols(&self) -> &[SymbolEntry] {
        &self.symbols
    }

    pub(crate) fn container(&self, symbol: &SymbolEntry) -> Option<&str> {
        let index = symbol.container? as usize;

        Some(&self.symbols[index].name)
    }

    pub(super) fn invalidate(&mut self) {
        self.text_hash = None;
    }
}
