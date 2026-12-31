use std::path::Path;

use greybel_core::Position;
use greybel_documents::Uri;
use schemars::JsonSchema;
use serde::Deserialize;

use super::index::{IndexedSymbol, SymbolIndex};
use super::{CodeError, CodeProject};
use crate::server::request::OptionalText;

/// A symbol given by name, or a position in a file.
#[derive(Debug, Deserialize, JsonSchema)]
pub struct SymbolTarget {
    /// Name or name path of a symbol, such as `format`, `App.utils.format` or a function's local `main.count`.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub symbol: Option<String>,
    /// File of the symbol or position, or a folder of the project; the current folder when absent.
    #[serde(default, deserialize_with = "OptionalText::deserialize")]
    pub path: Option<String>,
    /// One-based line of the position in `path`.
    pub line: Option<u32>,
    /// One-based column of the position in `path`.
    pub column: Option<u32>,
}

impl SymbolTarget {
    pub fn open_project(&self) -> Result<CodeProject, CodeError> {
        CodeProject::open(self.path.as_deref())
    }

    pub fn locate(&self, project: &CodeProject) -> Result<(Uri, Position), CodeError> {
        let file = match self.path.as_deref() {
            Some(path) if Path::new(path).is_file() => Some(project.resolve_file(path)?),
            _ => None,
        };

        match (&self.symbol, file, self.line, self.column) {
            (Some(name), file, None, None) => {
                let index = SymbolIndex::new(project);
                let symbol = match &file {
                    Some(file) => Self::resolve_from_file(&index, project, name, file)?,
                    None => index.resolve(name, None)?,
                };

                Ok((symbol.uri.clone(), symbol.name_position()))
            }
            (None, Some(file), Some(line), Some(column)) => Ok((file, Position::new(line, column))),
            _ => Err(CodeError::Target),
        }
    }

    fn resolve_from_file<'a>(
        index: &'a SymbolIndex,
        project: &CodeProject,
        name: &str,
        file: &Uri,
    ) -> Result<&'a IndexedSymbol, CodeError> {
        match index.resolve(name, Some(std::slice::from_ref(file))) {
            Err(CodeError::UnknownSymbol(_)) => {
                index.resolve(name, Some(&project.module_files(file)))
            }
            result => result,
        }
    }
}
