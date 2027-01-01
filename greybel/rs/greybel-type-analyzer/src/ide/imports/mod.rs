mod path;
mod renames;
mod summary;

use greybel_core::{Ast, ColumnSettings, NodeId, NodeKind, Position, Range, Span};
use greybel_documents::{Import, SourceFile, Uri};
pub(crate) use path::{ImportTarget, RelativePath};
pub use renames::FileRenames;
use summary::FileSummary;

use crate::analyzer::Analyzer;
use crate::database::CommentSource;
use crate::ide::{Hover, HoverKind, Location};
use crate::model::Documentation;

impl<'w> Analyzer<'w> {
    pub(crate) fn import_hover(self, uri: &Uri, position: Position) -> Option<Hover> {
        let (file, ast, offset) = self.locate(uri, position)?;
        let db = self.workspace().db();
        let (import, path) = self.import_at(file, ast, offset)?;
        let range = ast.lines().range(path, ColumnSettings::default());
        let Some(target) = self.import_target(file, import) else {
            return Some(Hover {
                range,
                text: format!("Import statement for {}", import.target),
                kind: HoverKind::Sentence,
                documentation: Some(Documentation {
                    description: Some(format!("Cannot find the file \"{}\".", import.target)),
                    ..Documentation::default()
                }),
            });
        };
        let mut description = FileSummary::new(self, target).text();

        let header = self.file_header(target).unwrap_or_default();

        if let Some(header_description) = &header.description {
            description.push_str("\n\n");
            description.push_str(header_description);
        }

        Some(Hover {
            range,
            text: format!(
                "Import statement for {}",
                Self::relative_label(file.uri(db), target.uri(db))
            ),
            kind: HoverKind::Sentence,
            documentation: Some(Documentation {
                description: Some(description),
                examples: header.examples,
                ..Documentation::default()
            }),
        })
    }

    pub(crate) fn import_definition(self, uri: &Uri, position: Position) -> Option<Location> {
        let (file, ast, offset) = self.locate(uri, position)?;
        let (import, _) = self.import_at(file, ast, offset)?;
        let target = self.import_target(file, import)?;
        let db = self.workspace().db();
        let target_ast = target.parse(db).ast()?;

        Some(Location {
            uri: target.uri(db).clone(),
            range: target_ast
                .lines()
                .range(Span::empty(0), ColumnSettings::default()),
        })
    }

    pub(crate) fn import_path_range(self, uri: &Uri, position: Position) -> Option<Range> {
        let (file, ast, offset) = self.locate(uri, position)?;
        let (_, path) = self.import_at(file, ast, offset)?;

        Some(ast.lines().range(path, ColumnSettings::default()))
    }

    fn import_at(self, file: SourceFile, ast: &Ast, offset: u32) -> Option<(&'w Import, Span)> {
        file.imports(self.workspace().db())
            .dependencies()
            .find_map(|import| {
                let path = Self::import_path(ast, import.node)?;

                (path.start <= offset && offset <= path.end).then_some((import, path))
            })
    }

    #[must_use]
    pub fn module_bindings(&self, uri: &Uri) -> Vec<(String, Uri)> {
        let db = self.workspace().db();
        let Some(file) = self.workspace().file(uri) else {
            return Vec::new();
        };
        let Some(ast) = file.parse(db).ast() else {
            return Vec::new();
        };

        file.imports(db)
            .dependencies()
            .filter_map(|import| {
                let NodeKind::Import(node) = ast.kind(import.node) else {
                    return None;
                };

                if ast.span(node.name).is_empty() {
                    return None;
                }

                let name = ast.text(node.name)?;
                let target = self.import_target(file, import)?;

                Some((name.to_owned(), target.uri(db).clone()))
            })
            .collect()
    }

    fn import_target(self, file: SourceFile, import: &Import) -> Option<SourceFile> {
        let db = self.workspace().db();

        file.links(db)
            .get(&import.target)
            .copied()
            .filter(|target| target.text(db).is_some())
    }

    fn import_path(ast: &Ast, node: NodeId) -> Option<Span> {
        let path = match ast.kind(node) {
            NodeKind::Include(include) => include.path,
            NodeKind::Import(import) => import.path,
            NodeKind::ImportCode(import) => import.original_directory,
            _ => return None,
        };

        Some(path.span())
    }

    #[must_use]
    pub fn file_documentation(&self, uri: &Uri) -> Option<Documentation> {
        self.file_header(self.workspace().file(uri)?)
    }

    fn file_header(self, target: SourceFile) -> Option<Documentation> {
        let db = self.workspace().db();
        let ast = target.parse(db).ast()?;
        let block = target.comments(db).blocks.first()?;
        let is_file_start = ast.lines().line(block.spans.first()?.start) == 1;

        is_file_start.then(|| Documentation {
            description: block.doc.description.clone(),
            examples: block.doc.examples.clone(),
            ..Documentation::default()
        })
    }

    fn relative_label(file: &Uri, target: &Uri) -> String {
        let file_path = file.comparable_path();
        let folder = file_path.rsplit_once('/').map_or("", |(folder, _)| folder);

        target
            .comparable_path()
            .starts_with(folder)
            .then(|| &target.path()[folder.len()..])
            .and_then(|remainder| remainder.strip_prefix('/'))
            .filter(|_| !folder.is_empty())
            .map_or_else(|| target.label(), str::to_owned)
    }
}
