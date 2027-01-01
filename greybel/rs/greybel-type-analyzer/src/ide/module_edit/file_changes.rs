use greybel_core::{Ast, ColumnSettings, NodeId, Span};
use greybel_documents::{SourceFile, Uri};

use super::{Binding, EditRefusal, ImportingFile};
use crate::analyzer::Analyzer;
use crate::ide::{RelativePath, TextEdit, WorkspaceEdit};

/// A module to import under `name`. `path` is the one of an existing import, for a target without a relative path.
#[derive(Debug, Clone, Copy)]
pub(in crate::ide) struct NewImport<'w> {
    pub name: &'w str,
    pub target: SourceFile,
    pub uri: &'w Uri,
    pub path: Option<&'w str>,
}

/// Whole lines, the newline of the last one included.
#[derive(Debug, Clone, Copy)]
pub(in crate::ide) struct LineRange(pub Span);

impl LineRange {
    /// The lines of the statement at `span` with the comments directly above, unless other code stands in them.
    pub(in crate::ide) fn from_statement(ast: &Ast, span: Span) -> Option<Self> {
        let source = ast.source();
        let lines = ast.lines();
        let (start, end) = (
            Self::line_start(ast, lines.line(span.start)),
            Self::line_start(ast, lines.line(span.end) + 1),
        );
        let after = source[span.end as usize..end as usize].trim();
        let is_alone = source[start as usize..span.start as usize]
            .trim()
            .is_empty()
            && (after.is_empty() || after.starts_with("//"));

        is_alone.then(|| Self(Span::new(Self::comment_start(ast, span.start), end)))
    }

    /// The start of the comments in the lines directly above the line of `offset`, or of that line.
    fn comment_start(ast: &Ast, offset: u32) -> u32 {
        let lines = ast.lines();
        let mut first = lines.line(offset);

        while let Some(start) = ast.comments.iter().find_map(|comment| {
            let start = lines.line(comment.span.start);
            let is_own_line = ast.source()
                [Self::line_start(ast, start) as usize..comment.span.start as usize]
                .trim()
                .is_empty();

            (is_own_line && lines.line(comment.span.end) + 1 == first).then_some(start)
        }) {
            first = start;
        }

        Self::line_start(ast, first)
    }

    fn line_start(ast: &Ast, line: u32) -> u32 {
        ast.lines()
            .line_start(line)
            .unwrap_or_else(|| offset(ast.source().len()))
    }

    /// Adds the blank lines below if a blank line stands above, so that only those above stay.
    fn with_blank_lines(self, source: &str) -> Span {
        let (above, below) = (
            &source[..self.0.start as usize],
            &source[self.0.end as usize..],
        );
        let is_blank_above = above.strip_suffix('\n').is_none_or(|above| {
            above
                .rsplit('\n')
                .next()
                .unwrap_or_default()
                .trim()
                .is_empty()
        });

        if !is_blank_above {
            return self.0;
        }

        let blank_lines: usize = below
            .split_inclusive('\n')
            .take_while(|line| line.trim().is_empty())
            .map(str::len)
            .sum();

        Span::new(self.0.start, self.0.end + offset(blank_lines))
    }

    /// The text of the lines with other names at the places in `names`.
    pub(in crate::ide) fn replace_names(self, ast: &Ast, mut names: Vec<(Span, &str)>) -> String {
        let mut text = String::new();
        let mut start = self.0.start;

        names.sort_by_key(|(span, _)| span.start);
        names.dedup();

        for (span, name) in names {
            text.push_str(ast.slice(Span::new(start, span.start)));
            text.push_str(name);
            start = span.end;
        }

        text.push_str(ast.slice(Span::new(start, self.0.end)));

        text
    }
}

#[derive(Debug, Clone, Copy)]
pub(in crate::ide) enum InsertionPlace {
    /// Above the comments directly above the statement.
    Before(NodeId),
    After(NodeId),
}

/// What changes in one file.
pub(in crate::ide) struct FileChanges<'w> {
    pub file: ImportingFile<'w>,
    /// Texts that take the place of others.
    pub replacements: Vec<(Span, String)>,
    pub new_imports: Vec<NewImport<'w>>,
    pub old_imports: Vec<Binding<'w>>,
    pub removal: Option<LineRange>,
    pub insertion: Option<(InsertionPlace, String)>,
}

impl<'w> FileChanges<'w> {
    pub(in crate::ide) fn new(file: ImportingFile<'w>) -> Self {
        Self {
            file,
            replacements: Vec::new(),
            new_imports: Vec::new(),
            old_imports: Vec::new(),
            removal: None,
            insertion: None,
        }
    }

    pub(in crate::ide) fn add_import(&mut self, import: NewImport<'w>) -> Result<(), EditRefusal> {
        let other = self
            .file
            .bindings
            .iter()
            .find(|binding| binding.name == import.name)
            .map(|binding| self.file.ast.span(binding.node))
            .or_else(|| self.file.variable_uses(import.name).next());

        if let Some(span) = other {
            return Err(self.file.refusal(
                span,
                format!(
                    "`{}` is something else here than the module of {}",
                    import.name,
                    import.uri.label()
                ),
            ));
        }

        self.new_imports.push(import);

        Ok(())
    }

    fn newline(&self) -> &'static str {
        if self.file.ast.source().contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        }
    }

    fn to_text_edits(&self, has_dotted_imports: bool) -> Vec<TextEdit> {
        let ast = self.file.ast;
        let mut edits = self.code_edits();

        edits.extend(self.import_edits(has_dotted_imports, self.newline()));
        edits.sort_by_key(|(span, _)| (span.start, span.end));
        edits.dedup();

        edits
            .into_iter()
            .map(|(span, new_text)| TextEdit {
                range: ast.lines().range(span, ColumnSettings::default()),
                new_text,
            })
            .collect()
    }

    /// The text of the file with the changes outside its imports.
    pub(in crate::ide) fn edited_code(&self) -> String {
        let source = self.file.ast.source();
        let mut edits = self.code_edits();
        let mut text = String::new();
        let mut start = 0;

        edits.sort_by_key(|(span, _)| (span.start, span.end));
        edits.dedup();

        for (span, new_text) in edits {
            text.push_str(&source[start..span.start as usize]);
            text.push_str(&new_text);
            start = span.end as usize;
        }

        text.push_str(&source[start..]);

        text
    }

    fn code_edits(&self) -> Vec<(Span, String)> {
        let ast = self.file.ast;
        let source = ast.source();
        let mut edits: Vec<(Span, String)> = self
            .replacements
            .iter()
            .map(|(span, text)| {
                let text = text.replace("\r\n", "\n");

                (*span, text.replace('\n', self.newline()))
            })
            .collect();

        edits.extend(
            self.removal
                .map(|lines| (lines.with_blank_lines(source), String::new())),
        );

        if let Some((place, text)) = &self.insertion {
            let start = match *place {
                InsertionPlace::Before(statement) => {
                    LineRange::comment_start(ast, ast.span(statement).start)
                }
                InsertionPlace::After(statement) => {
                    LineRange::line_start(ast, ast.lines().line(ast.span(statement).end) + 1)
                }
            };
            let (above, below) = source.split_at(start as usize);
            let is_blank = |line: Option<&str>| line.is_none_or(|line| line.trim().is_empty());
            let before = if is_blank(above.lines().next_back()) {
                ""
            } else {
                "\n"
            };
            let after = if is_blank(below.lines().next()) {
                ""
            } else {
                "\n"
            };
            let text = format!("{before}{}\n{after}", text.trim_end()).replace("\r\n", "\n");

            edits.push((Span::empty(start), text.replace('\n', self.newline())));
        }

        edits
    }

    /// New imports take the place of a removed one, or follow the last one.
    fn import_edits(&self, has_dotted_imports: bool, newline: &str) -> Vec<(Span, String)> {
        let ast = self.file.ast;
        let line_of = |node: NodeId| {
            let line = ast.lines().line(ast.span(node).start);

            Span::new(
                LineRange::line_start(ast, line),
                LineRange::line_start(ast, line + 1),
            )
        };
        let directives: Vec<String> = self
            .new_imports
            .iter()
            .map(|import| {
                let path = self.path_to(import, has_dotted_imports);

                format!("#import {} from \"{path}\"{newline}", import.name)
            })
            .collect();
        let mut text = directives.concat();
        let mut edits: Vec<(Span, String)> = self
            .old_imports
            .iter()
            .map(|binding| (line_of(binding.node), std::mem::take(&mut text)))
            .collect();

        if !text.is_empty() {
            let last = self
                .file
                .bindings
                .iter()
                .map(|binding| line_of(binding.node).end)
                .max();
            let start = last.unwrap_or_else(|| self.first_import_start());

            edits.push((Span::empty(start), text));
        }

        edits
    }

    fn path_to(&self, import: &NewImport<'_>, has_dotted_imports: bool) -> String {
        match (
            RelativePath::resolve(self.file.uri, import.uri),
            import.path,
        ) {
            (Some(path), _) if has_dotted_imports && !path.starts_with("../") => {
                format!("./{path}")
            }
            (Some(path), _) => path,
            (None, Some(path)) => path.to_owned(),
            (None, None) => import.uri.to_string(),
        }
    }

    /// The start of a file without imports, below the comment in its first line: that one is about the file. Of a longer
    /// comment that leads on to code only the first line stays above, as the rest is about the code.
    fn first_import_start(&self) -> u32 {
        let ast = self.file.ast;
        let lines = ast.lines();
        let is_comment = |line: u32| {
            ast.comments
                .iter()
                .any(|comment| !comment.is_multiline && lines.line(comment.span.start) == line)
                && ast
                    .slice(Span::new(
                        LineRange::line_start(ast, line),
                        LineRange::line_start(ast, line + 1),
                    ))
                    .trim_start()
                    .starts_with("//")
        };
        let comment_lines = (1..=lines.line_count())
            .take_while(|&line| is_comment(line))
            .count();
        let after = offset(comment_lines) + 1;
        let is_blank_after = ast
            .slice(Span::new(
                LineRange::line_start(ast, after),
                LineRange::line_start(ast, after + 1),
            ))
            .trim()
            .is_empty();
        let line = if is_blank_after { after } else { after.min(2) };

        LineRange::line_start(ast, line)
    }
}

impl<'w> Analyzer<'w> {
    pub(in crate::ide) fn write_changes(self, changes: &[FileChanges<'w>]) -> WorkspaceEdit {
        let has_dotted_imports = self.has_dotted_imports();
        let mut edit = WorkspaceEdit::default();

        for change in changes {
            edit.changes.insert(
                change.file.uri.clone(),
                change.to_text_edits(has_dotted_imports),
            );
        }

        edit
    }

    /// Whether the project writes `./` before the path of a file in the same folder.
    fn has_dotted_imports(self) -> bool {
        let db = self.workspace().db();

        self.workspace()
            .files()
            .filter(|file| file.text(db).is_some())
            .any(|file| {
                file.imports(db)
                    .dependencies()
                    .any(|import| import.target.starts_with("./"))
            })
    }
}

fn offset(value: usize) -> u32 {
    u32::try_from(value).expect("value fits the target integer type")
}
