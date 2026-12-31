use greybel_core::{Position, Range};
use greybel_documents::Uri;
use greybel_library::Library;
use greybel_type_analyzer::{DocumentSymbol, SymbolKind};

use super::{CodeError, CodeProject};

pub struct IndexedSymbol {
    pub name_path: String,
    pub kind: SymbolKind,
    pub uri: Uri,
    pub range: Range,
    pub selection_range: Range,
}

impl IndexedSymbol {
    pub fn name_position(&self) -> Position {
        let leaf = self.name_path.rsplit('.').next().unwrap_or(&self.name_path);

        Self::compute_leaf_position(self.selection_range, leaf)
    }

    pub fn compute_leaf_position(selection: Range, leaf: &str) -> Position {
        let length = u32::try_from(leaf.chars().count()).unwrap_or(0);
        let end = selection.end;

        if end.line == selection.start.line && end.character >= selection.start.character + length {
            Position::new(end.line, end.character - length)
        } else {
            selection.start
        }
    }
}

struct ModuleBinding {
    file: Uri,
    name: String,
    target: Uri,
}

pub enum SymbolScope {
    File(Vec<Uri>),
    Folder(Uri),
    Project,
}

impl SymbolScope {
    fn contains(&self, uri: &Uri) -> bool {
        if Library::is_module(uri) && !Library::is_public(uri) {
            return false;
        }

        match self {
            Self::File(files) => files.contains(uri),
            Self::Folder(folder) => {
                Library::is_module(uri)
                    || uri
                        .to_string()
                        .starts_with(&format!("{}/", folder.to_string().trim_end_matches('/')))
            }
            Self::Project => true,
        }
    }
}

pub struct SymbolIndex {
    symbols: Vec<IndexedSymbol>,
    modules: Vec<ModuleBinding>,
}

impl SymbolIndex {
    const CANDIDATE_LIMIT: usize = 10;

    pub fn new(project: &CodeProject) -> Self {
        let analyzer = project.analyzer();
        let mut symbols = Vec::new();
        let mut modules = Vec::new();

        for uri in project.files().iter().chain(project.library_files()) {
            let mut document_symbols = analyzer.document_symbols(uri);

            if let Some(binding) = Library::binding(uri) {
                for symbol in &mut document_symbols {
                    let is_qualified =
                        symbol.name == binding || symbol.name.starts_with(&format!("{binding}."));

                    if !is_qualified {
                        symbol.name = format!("{binding}.{}", symbol.name);
                    }
                }
            }

            Self::add(uri, None, document_symbols, &mut symbols);
            modules.extend(
                analyzer
                    .module_bindings(uri)
                    .into_iter()
                    .map(|(name, target)| ModuleBinding {
                        file: uri.clone(),
                        name,
                        target,
                    }),
            );
        }

        Self { symbols, modules }
    }

    pub fn search<'a>(&'a self, query: &str, scope: &SymbolScope) -> Vec<&'a IndexedSymbol> {
        let query = query.to_lowercase();
        let is_path_query = query.contains('.');
        let mut listed_paths = std::collections::HashSet::new();

        self.symbols
            .iter()
            .filter(|symbol| scope.contains(&symbol.uri))
            .filter(|symbol| {
                let name = if is_path_query {
                    symbol.name_path.as_str()
                } else {
                    symbol
                        .name_path
                        .rsplit('.')
                        .next()
                        .unwrap_or(&symbol.name_path)
                };

                name.to_lowercase().contains(&query)
            })
            .filter(|symbol| listed_paths.insert(symbol.name_path.as_str()))
            .collect()
    }

    pub fn resolve(&self, name: &str, files: Option<&[Uri]>) -> Result<&IndexedSymbol, CodeError> {
        let is_in_file =
            |symbol: &&IndexedSymbol| files.is_none_or(|files| files.contains(&symbol.uri));

        if let Some(symbol) = self
            .symbols
            .iter()
            .filter(is_in_file)
            .find(|symbol| symbol.name_path == name)
        {
            return Ok(symbol);
        }

        let suffix = format!(".{name}");
        let matches: Vec<&IndexedSymbol> = self
            .symbols
            .iter()
            .filter(is_in_file)
            .filter(|symbol| symbol.name_path.ends_with(&suffix))
            .collect();

        match matches.as_slice() {
            [] => self
                .resolve_in_module(name, files)
                .ok_or_else(|| CodeError::UnknownSymbol(name.to_owned())),
            [first, others @ ..]
                if others
                    .iter()
                    .all(|symbol| symbol.name_path == first.name_path) =>
            {
                Ok(first)
            }
            _ => {
                let mut candidates: Vec<String> = matches
                    .iter()
                    .map(|symbol| {
                        format!(
                            "{} at {}",
                            symbol.name_path,
                            CodeProject::format_place(&symbol.uri, symbol.name_position())
                        )
                    })
                    .collect();

                candidates.dedup();
                candidates.truncate(Self::CANDIDATE_LIMIT);

                Err(CodeError::AmbiguousSymbol {
                    name: name.to_owned(),
                    candidates: candidates.join("\n"),
                })
            }
        }
    }

    fn resolve_in_module(&self, name: &str, files: Option<&[Uri]>) -> Option<&IndexedSymbol> {
        let (module, remainder) = name.split_once('.')?;
        let targets: Vec<&Uri> = self
            .modules
            .iter()
            .filter(|binding| binding.name == module)
            .filter(|binding| files.is_none_or(|files| files.contains(&binding.file)))
            .map(|binding| &binding.target)
            .collect();
        let mut symbols = targets.into_iter().filter_map(|target| {
            self.resolve(remainder, Some(std::slice::from_ref(target)))
                .ok()
        });
        let first = symbols.next()?;

        symbols
            .all(|symbol| std::ptr::eq(symbol, first))
            .then_some(first)
    }

    fn add(
        uri: &Uri,
        container: Option<&str>,
        symbols: Vec<DocumentSymbol>,
        index: &mut Vec<IndexedSymbol>,
    ) {
        for symbol in symbols {
            let name_path = match container {
                Some(container) => format!("{container}.{}", symbol.name),
                None => symbol.name.clone(),
            };

            index.push(IndexedSymbol {
                name_path: name_path.clone(),
                kind: symbol.kind,
                uri: uri.clone(),
                range: symbol.range,
                selection_range: symbol.selection_range,
            });
            Self::add(uri, Some(&name_path), symbol.children, index);
        }
    }
}
