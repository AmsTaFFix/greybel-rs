mod edit;
mod name_conflict;

use std::sync::Arc;

pub use edit::{TextEdit, WorkspaceEdit};
use greybel_core::{Ast, Lexer, LiteralValue, NodeId, NodeKind, Position, Range, Span};
use greybel_documents::{SourceFile, Uri};
use greybel_symbols::contextual_keywords::AS;
pub use name_conflict::NameConflict;

use crate::analysis::Analysis;
use crate::analyzer::{Analyzer, TypedPlace};
use crate::annotation::type_name_at;
use crate::database::CommentSource;
use crate::ide::navigation::{ImportFlow, LinkScope, ReferenceSearch, ReferenceSet};
use crate::ide::{Context, Location};
use crate::member_access::MemberAccess;

#[derive(Clone, Copy)]
enum Shorthand {
    MapLiteral,
    DestructuringTarget,
}

struct SharedName<'a> {
    shorthand: Shorthand,
    old: &'a str,
    is_key_rename: bool,
    is_variable_rename: bool,
}

impl<'w> Analyzer<'w> {
    #[must_use]
    pub fn prepare_rename(&self, uri: &Uri, position: Position) -> Option<Range> {
        let (file, ast, offset) = self.locate(uri, position)?;

        if let Some((name, _)) = self.documented_parameter_at(file, ast, offset) {
            return Some(Self::range(ast, name));
        }

        let name = Self::name_at(ast, offset);

        if let Some(span) = type_name_at(ast, offset) {
            let is_class =
                self.analyses_of(file, name.as_deref())
                    .into_iter()
                    .any(|(analysis, document)| {
                        self.start_slots(analysis, document, ast, offset).is_some()
                    });

            return is_class.then(|| Self::range(ast, span));
        }

        let name_in = |analysis: &Analysis, document| {
            if let Some((_, span)) = analysis.model().member_declaration_at(document, offset) {
                return Some(Self::range(ast, span));
            }

            let (node, _) = Context::new(ast, analysis, document, offset)
                .referenced_slots()
                .filter(|&(node, _)| Self::is_name(ast, node))?;

            Some(Self::range(ast, MemberAccess::name_span(ast, node)))
        };

        self.analyses_of(file, name.as_deref())
            .into_iter()
            .find_map(|(analysis, document)| name_in(analysis, document))
            .or_else(|| self.find_in_context(file, offset, TypedPlace::Receiver, name_in))
    }

    fn is_name(ast: &Ast, node: NodeId) -> bool {
        match ast.kind(node) {
            NodeKind::Identifier(_) => true,
            NodeKind::Literal(literal) => matches!(literal.value, LiteralValue::String(_)),
            _ => false,
        }
    }

    /// Renaming an export also renames the `#import {name}` bindings that repeat its name and their uses,
    /// and only the imported name of `#import {name as alias}`. Renaming an imported name in the importing
    /// file renames the local name only, as `#import {name as new}`.
    #[must_use]
    pub fn rename(&self, uri: &Uri, position: Position, name: &str) -> Option<WorkspaceEdit> {
        self.prepare_rename(uri, position)?;
        if !self.is_identifier(name) {
            return None;
        }

        let (file, ast, offset) = self.locate(uri, position)?;
        let position = match self.documented_parameter_at(file, ast, offset) {
            Some((_, parameter)) => Self::range(ast, Span::empty(parameter)).start,
            None => position,
        };
        let (file, _, offset) = self.locate(uri, position)?;
        let (mut set, analyses) = ReferenceSearch::new(*self, ImportFlow::Name, LinkScope::Group)
            .with_new_name(name)
            .run(file, offset);

        set.locations
            .extend(self.param_tag_locations(uri, position));

        let mut edit = WorkspaceEdit {
            group: std::mem::take(&mut set.group),
            builtin_uses: std::mem::take(&mut set.builtin_uses),
            name_conflict: analyses
                .iter()
                .find_map(|(analysis, slots)| self.find_name_conflict(analysis, slots, name)),
            ..WorkspaceEdit::default()
        };

        for location in Self::sort_locations(std::mem::take(&mut set.locations)) {
            let text = match self.shared_name_at(&location, &set) {
                Some(SharedName {
                    shorthand,
                    old,
                    is_key_rename,
                    is_variable_rename,
                }) if is_key_rename != is_variable_rename => {
                    let (key, variable) = if is_key_rename {
                        (name, old)
                    } else {
                        (old, name)
                    };

                    match shorthand {
                        Shorthand::MapLiteral => format!("\"{key}\": {variable}"),
                        Shorthand::DestructuringTarget => format!("{key} {AS} {variable}"),
                    }
                }
                _ => name.to_owned(),
            };

            edit.add(location, text);
        }

        let possible = set
            .possible_references
            .into_iter()
            .map(|(_, location)| location);

        for location in Self::sort_locations(possible.collect()) {
            edit.add_possible(location, name.to_owned());
        }

        let passed_names = set.passed_names.into_iter().map(|(_, location)| location);

        for location in Self::sort_locations(passed_names.collect()) {
            edit.add_passed_name(location, name.to_owned());
        }

        Some(edit)
    }

    fn shared_name_at(self, location: &Location, set: &ReferenceSet) -> Option<SharedName<'w>> {
        let file = self.workspace().file(&location.uri)?;
        let ast = file.parse(self.workspace().db()).ast()?;
        let is_rename_target = |node: NodeId| set.sites.contains(&(file, node));

        ast.nodes().iter().find_map(|(_, node)| {
            let (keys, variable, shorthand) = match &node.kind {
                NodeKind::MapEntry(entry) if entry.shorthand => {
                    ([entry.key, entry.key], entry.value, Shorthand::MapLiteral)
                }
                NodeKind::Assignment(assignment) => {
                    let NodeKind::Unary(unary) = ast.kind(assignment.init) else {
                        return None;
                    };
                    let key = match ast.kind(unary.argument) {
                        NodeKind::Member(member) => member.identifier,
                        NodeKind::Index(index) => index.index,
                        _ => return None,
                    };

                    (
                        [unary.argument, key],
                        assignment.variable,
                        Shorthand::DestructuringTarget,
                    )
                }
                _ => return None,
            };
            let span = ast.span(variable);
            let is_shared = ast.span(keys[1]) == span
                && !span.is_empty()
                && Self::range(ast, span) == location.range;

            is_shared.then(|| SharedName {
                shorthand,
                old: ast.slice(span),
                is_key_rename: keys.into_iter().any(is_rename_target),
                is_variable_rename: is_rename_target(variable),
            })
        })
    }

    fn documented_parameter_at(
        self,
        file: SourceFile,
        ast: &Ast,
        offset: u32,
    ) -> Option<(Span, u32)> {
        let comments = file.comments(self.workspace().db());
        let (block, name, span) = comments.blocks.iter().find_map(|block| {
            block
                .param_names()
                .find(|(_, span)| span.start <= offset && offset <= span.end)
                .map(|(param, span)| (block, param.name.as_str(), span))
        })?;

        self.analyses_of(file, Some(name))
            .into_iter()
            .find_map(|(analysis, document)| {
                let model = analysis.model();

                model.functions().find_map(|function| {
                    let data = model.function(function);
                    let is_documented_function = data.site.document == document
                        && data
                            .doc
                            .as_ref()
                            .is_some_and(|doc| Arc::ptr_eq(doc, &block.doc));
                    let parameter = data
                        .parameters
                        .iter()
                        .find(|parameter| is_documented_function && parameter.name == name)?;

                    Some((span, ast.span(parameter.node).start))
                })
            })
    }

    fn param_tag_locations(self, uri: &Uri, position: Position) -> Vec<Location> {
        let Some((file, ast, offset)) = self.locate(uri, position) else {
            return Vec::new();
        };
        let db = self.workspace().db();
        let name = Self::name_at(ast, offset);
        let mut locations = Vec::new();

        for (analysis, document) in self.analyses_of(file, name.as_deref()) {
            let Some((_, slots)) = Context::new(ast, analysis, document, offset).referenced_slots()
            else {
                continue;
            };
            let model = analysis.model();

            for function in model.functions() {
                let data = model.function(function);
                let parameter = data
                    .parameters
                    .iter()
                    .find(|parameter| slots.contains(&parameter.slot));
                let (Some(parameter), Some(doc)) = (parameter, &data.doc) else {
                    continue;
                };
                let Some(&doc_file) = analysis.documents().get(data.site.document as usize) else {
                    continue;
                };
                let Some(doc_ast) = doc_file.parse(db).ast() else {
                    continue;
                };
                let comments = doc_file.comments(db);
                let Some(block) = comments
                    .blocks
                    .iter()
                    .find(|block| Arc::ptr_eq(&block.doc, doc))
                else {
                    continue;
                };

                locations.extend(
                    block
                        .param_names()
                        .filter(|(param, _)| param.name == parameter.name)
                        .map(|(_, span)| Location {
                            uri: doc_file.uri(db).clone(),
                            range: Self::range(doc_ast, span),
                        }),
                );
            }
        }

        locations
    }

    fn is_identifier(self, name: &str) -> bool {
        let options = &self.workspace().options().parser;
        let lexer = Lexer::with_grammar(name, options.grammar());
        let mut tokens = lexer.tokens();
        let first = tokens.next().and_then(|token| token.ok());
        let identifier = first
            .as_ref()
            .and_then(|token| token.as_identifier())
            .is_some_and(|identifier| identifier.name(name) == name);

        identifier && tokens.next().is_none()
    }
}
