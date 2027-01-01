use std::collections::BTreeMap;

use greybel_core::{Ast, NodeId, NodeKind, Position, Range, Span};
use greybel_documents::{ImportKind, Uri};

use super::{
    EditRefusal, ImportingFile, LineRange, ModuleFile, Result, contains, defined_names, is_variable,
};
use crate::analyzer::Analyzer;
use crate::database::CommentSource;
use crate::ide::navigation::{ImportFlow, LinkScope, ReferenceSet};
use crate::ide::{Location, MemberLink};
use crate::member_access::MemberAccess;

/// `Name.member = value` in the file of the module `Name`.
pub struct ModuleMember<'w> {
    pub module: ModuleFile<'w>,
    pub name: &'w str,
    pub statement: NodeId,
    pub key: NodeId,
    pub lines: LineRange,
}

impl<'w> ModuleMember<'w> {
    pub fn contains(&self, span: Span) -> bool {
        contains(self.lines.0, span)
    }

    /// The uses through the name of the module that the written code shows, without those in files where that name can
    /// be a variable.
    pub fn written_uses(&self, analyzer: Analyzer<'w>) -> Result<Uses<'w>> {
        let mut uses = Uses::new();

        for file in analyzer.importing_files(&self.module) {
            let ast = file.ast;
            let mut spans = Vec::new();

            for (access, _) in self.module.accesses_in(&file) {
                match access.name_text(ast) {
                    Some(name) if name == self.name => spans.push(ast.span(access.base)),
                    None if !matches!(ast.kind(access.key), NodeKind::Literal(_)) => {
                        return Err(file.refusal(
                            ast.span(access.key),
                            format!("the computed key can be `{}`", self.name),
                        ));
                    }
                    _ => {}
                }
            }

            if !spans.is_empty() && !self.is_module_name_hidden(&file) {
                uses.insert(file.uri, (file, spans));
            }
        }

        Ok(uses)
    }

    /// Whether the name of the module can be a variable somewhere in `file`.
    fn is_module_name_hidden(&self, file: &ImportingFile<'w>) -> bool {
        let module = &self.module;
        let nodes = file
            .ast
            .nodes()
            .iter()
            .map(|(node, _)| node)
            .filter(|&node| {
                let is_declaration = file.file == module.source.file
                    && matches!(file.ast.kind(node), NodeKind::Assignment(assignment)
                        if assignment.variable == module.declaration);

                !is_declaration
            });

        defined_names(file.ast, nodes)
            .into_iter()
            .any(|(name, _)| Some(name) == module.name_in(file))
    }

    /// The uses, each through the name of the module.
    pub fn find_uses(&self, analyzer: Analyzer<'w>) -> Result<Uses<'w>> {
        let source = &self.module.source;
        let key = Analyzer::range(source.ast, source.ast.span(self.key));
        let set =
            analyzer.reference_set(source.uri, key.start, ImportFlow::Value, LinkScope::Group);

        self.check_references(&set)?;

        let mut uses = Uses::new();

        for location in Analyzer::sort_locations(set.locations) {
            let file = analyzer
                .workspace()
                .file(&location.uri)
                .and_then(|file| ImportingFile::new(analyzer, file));
            let Some(file) = file else {
                continue;
            };
            let base = self
                .module
                .name_in(&file)
                .and_then(|name| Analyzer::module_before_key(file.ast, location.range, name));
            let Some(base) = base else {
                return Err(EditRefusal::at(
                    location,
                    format!(
                        "`{}` isn't used here through the name of its module",
                        self.name
                    ),
                ));
            };
            let (_, spans) = uses.entry(file.uri).or_insert_with(|| (file, Vec::new()));

            spans.push(base);
        }

        Ok(uses)
    }

    fn check_references(&self, set: &ReferenceSet) -> Result<()> {
        if let Some(other) = set.group.first() {
            let (location, reason) = match &other.link {
                MemberLink::Use { text, location } => {
                    (location, format!("`{text}` can also be `{}`", other.name))
                }
                MemberLink::Override => (
                    &other.location,
                    format!("`{}` and the member override one another", other.name),
                ),
                MemberLink::TypeDeclaration { name } => (
                    &other.location,
                    format!("the type `{name}` declares the member"),
                ),
            };

            return Err(EditRefusal::at(location.clone(), reason));
        }

        if let Some(builtin) = set.builtin_uses.first() {
            return Err(EditRefusal::at(
                builtin.location.clone(),
                format!("`{}` can also be a built-in method", builtin.text),
            ));
        }

        let possible = Analyzer::sort_locations(
            set.possible_references
                .iter()
                .map(|(_, location)| location.clone())
                .collect(),
        );

        if let Some((first, others)) = possible.split_first() {
            let others = match others.len() {
                0 => String::new(),
                count => format!(", like {count} more"),
            };

            return Err(EditRefusal::at(
                first.clone(),
                format!(
                    "this `{}` belongs to a value of unknown type{others}",
                    self.name
                ),
            ));
        }

        match set.computed_keys.first() {
            Some(location) => Err(EditRefusal::at(
                location.clone(),
                "the member is used through a computed key",
            )),
            None => Ok(()),
        }
    }
}

/// The files that use the member, each with the places of `Name` in `Name.member`.
pub type Uses<'w> = BTreeMap<&'w Uri, (ImportingFile<'w>, Vec<Span>)>;

impl<'w> Analyzer<'w> {
    pub(in crate::ide) fn find_module_member(
        self,
        uri: &Uri,
        position: Position,
    ) -> Result<ModuleMember<'w>> {
        if let Some(member) = self.module_member_at(uri, position)? {
            return Ok(member);
        }

        for location in self.definition(uri, position) {
            if let Some(member) = self.module_member_at(&location.uri, location.range.start)? {
                return Ok(member);
            }
        }

        let place = Location {
            uri: uri.clone(),
            range: Range::new(position, position),
        };

        Err(EditRefusal::at(
            place,
            "there is no member that a module defines with `Name.member = value`",
        ))
    }

    /// `None` if there is no name of a member in a statement `Name.member = value` of a module `Name`, as in a file that
    /// replaces the member of another one.
    pub(in crate::ide) fn module_member_at(
        self,
        uri: &Uri,
        position: Position,
    ) -> Result<Option<ModuleMember<'w>>> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Ok(None);
        };
        let definitions: Vec<(NodeId, NodeId, NodeId)> = ast
            .body()
            .iter()
            .filter_map(|&statement| {
                let NodeKind::Assignment(assignment) = ast.kind(statement) else {
                    return None;
                };
                let NodeKind::Member(member) = ast.kind(assignment.variable) else {
                    return None;
                };

                is_variable(ast, member.base).then_some((statement, member.base, member.identifier))
            })
            .collect();
        let member = definitions.iter().copied().find(|&(_, _, key)| {
            let span = ast.span(key);

            span.start <= offset && offset <= span.end
        });
        let Some((statement, base, key)) = member else {
            return Ok(None);
        };
        let is_import = ImportingFile::new(self, file).is_some_and(|file| {
            ast.name(base)
                .is_some_and(|name| file.binding_named(name).is_some())
        });

        if is_import {
            return Ok(None);
        }

        let module = ModuleFile::new(self, file)?;

        if ast.name(base) != Some(module.name) {
            return Ok(None);
        }

        let name = ast.text(key).unwrap_or_default();
        let again = definitions
            .iter()
            .filter(|&&(_, base, key)| {
                ast.name(base) == Some(module.name) && ast.text(key) == Some(name)
            })
            .nth(1);

        if let Some(&(_, _, again)) = again {
            return Err(module.source.refusal(
                ast.span(again),
                format!("`{name}` is defined a second time"),
            ));
        }

        let Some(lines) = LineRange::from_statement(ast, ast.span(statement)) else {
            return Err(module.source.refusal(
                ast.span(key),
                "other code stands in the lines of the member",
            ));
        };
        let blocks = &file.comments(self.workspace().db()).blocks;
        let declares_type = blocks.iter().any(|block| {
            block.spans.iter().any(|&span| contains(lines.0, span))
                && !(block.doc.types.is_empty() && block.doc.aliases.is_empty())
        });

        if declares_type {
            return Err(module
                .source
                .refusal(ast.span(key), "the comment of the member declares a type"));
        }

        Ok(Some(ModuleMember {
            module,
            name,
            statement,
            key,
            lines,
        }))
    }

    /// The place of `module` in `module.key`, `module["key"]` or a call like `module.hasIndex("key")`.
    fn module_before_key(ast: &Ast, key: Range, module: &str) -> Option<Span> {
        ast.nodes().iter().find_map(|(id, _)| {
            let access = MemberAccess::from_node(ast, id)?;
            let base = ast.span(access.base);
            let key_span = MemberAccess::name_span(ast, access.key);
            let is_read = is_variable(ast, access.base)
                && ast.name(access.base) == Some(module)
                && base.end <= key_span.start
                && Self::range(ast, key_span) == key;

            is_read.then_some(base)
        })
    }

    /// The file of `module` and those that import it.
    pub(in crate::ide) fn importing_files(self, module: &ModuleFile<'w>) -> Vec<ImportingFile<'w>> {
        let workspace = self.workspace();

        self.importers(ImportKind::runs_code)
            .remove(module.source.uri)
            .unwrap_or_default()
            .iter()
            .chain([module.source.uri])
            .filter_map(|uri| ImportingFile::new(self, workspace.file(uri)?))
            .filter(|file| module.name_in(file).is_some())
            .collect()
    }
}
