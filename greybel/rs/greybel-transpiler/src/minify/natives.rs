use std::borrow::Cow;

use greybel_core::syntax::{Identifier, IdentifierKind, Literal};
use greybel_core::{Ast, LiteralValue, Node, NodeId, NodeKind, Visitor};
use greybel_symbols::Keyword;
use greybel_symbols::names::{GLOBALS, SCOPES};
use greybel_symbols::types::{FUNC_REF, LIST, MAP, NUMBER, STRING};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::names::NameTable;

const SKIPPED_NAMES: &[&str] = &[LIST, MAP, STRING, NUMBER, FUNC_REF];
const ADDRESS_OF: &str = "=@";
const NEW_LINE_LENGTH: usize = 1;

#[derive(Debug, Clone, Default)]
pub(super) struct NativeAliasTable {
    aliases: FxHashMap<Box<str>, Box<str>>,
    order: Vec<(Box<str>, Box<str>)>,
}

impl NativeAliasTable {
    pub(super) fn from_asts(
        asts: &[&Ast],
        native_functions: &[String],
        excluded_names: &[String],
        variables: &mut NameTable,
    ) -> Self {
        let native_names: FxHashSet<&str> = native_functions
            .iter()
            .map(String::as_str)
            .filter(|name| {
                !SKIPPED_NAMES.contains(name)
                    && *name != Keyword::ImportCode.as_str()
                    && !excluded_names.iter().any(|other| other == name)
            })
            .collect();
        let mut usage = NativeUsage {
            ast: asts.first().copied(),
            native_names: &native_names,
            counts: FxHashMap::default(),
            exclusions: FxHashSet::default(),
            is_dynamic: false,
        };

        for &ast in asts {
            usage.ast = Some(ast);
            ast.walk(ast.root(), &mut usage);
        }

        if usage.is_dynamic {
            return Self::default();
        }

        let globals_length = variables.alias(GLOBALS).unwrap_or(GLOBALS).chars().count();
        let mut candidates: Vec<(&str, usize)> = usage
            .counts
            .into_iter()
            .filter(|(name, _)| !usage.exclusions.contains(name))
            .collect();

        candidates.sort_by(|(left, left_count), (right, right_count)| {
            (right_count * right.len())
                .cmp(&(left_count * left.len()))
                .then_with(|| left.cmp(right))
        });

        let mut table = Self::default();

        for (name, count) in candidates {
            let alias_length = variables.next_alias_length();
            let name_length = name.chars().count();
            let line_length = globals_length
                + 1
                + alias_length
                + ADDRESS_OF.len()
                + name_length
                + NEW_LINE_LENGTH;

            if count * name_length.saturating_sub(alias_length) <= line_length {
                continue;
            }

            let Some(alias) = variables.create(&format!("\0native:{name}")) else {
                continue;
            };
            let alias: Box<str> = alias.into();

            table.aliases.insert(name.into(), alias.clone());
            table.order.push((name.into(), alias));
        }

        table
    }

    pub(super) fn alias(&self, name: &str) -> Option<&str> {
        self.aliases.get(name).map(AsRef::as_ref)
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.order
            .iter()
            .map(|(name, alias)| (name.as_ref(), alias.as_ref()))
    }
}

struct NativeUsage<'a> {
    ast: Option<&'a Ast>,
    native_names: &'a FxHashSet<&'a str>,
    counts: FxHashMap<&'a str, usize>,
    exclusions: FxHashSet<&'a str>,
    is_dynamic: bool,
}

impl<'a> NativeUsage<'a> {
    fn native_name(&self, name: &str) -> Option<&'a str> {
        self.native_names.get(name).copied()
    }

    fn add_identifier(&mut self, ast: &Ast, identifier: &Identifier) {
        let Some(name) = self.native_name(ast.resolve(identifier.name)) else {
            return;
        };

        match identifier.kind {
            IdentifierKind::Variable => *self.counts.entry(name).or_default() += 1,
            IdentifierKind::Argument | IdentifierKind::ForInVariable => {
                self.exclusions.insert(name);
            }
            IdentifierKind::Property => {}
        }
    }

    fn add_write(&mut self, ast: &Ast, target: NodeId) {
        let (base, key) = match ast.kind(target) {
            NodeKind::Identifier(identifier) => {
                if let Some(name) = self.native_name(ast.resolve(identifier.name)) {
                    self.exclusions.insert(name);
                }

                return;
            }
            NodeKind::Member(member) => (
                member.base,
                Self::identifier_name(ast, member.identifier).map(Cow::Borrowed),
            ),
            NodeKind::Index(index) => (index.base, Self::read_string_literal(ast, index.index)),
            _ => return,
        };

        if !Self::identifier_name(ast, base).is_some_and(|name| SCOPES.contains(&name)) {
            return;
        }

        match key {
            Some(key) => {
                if let Some(name) = self.native_name(&key) {
                    self.exclusions.insert(name);
                }
            }
            None => self.is_dynamic = true,
        }
    }

    fn identifier_name(ast: &Ast, id: NodeId) -> Option<&str> {
        match ast.kind(id) {
            NodeKind::Identifier(identifier) => Some(ast.resolve(identifier.name)),
            _ => None,
        }
    }

    fn read_string_literal(ast: &Ast, id: NodeId) -> Option<Cow<'_, str>> {
        match ast.kind(id) {
            NodeKind::Literal(Literal {
                value: LiteralValue::String(text),
                ..
            }) => Some(text.read(ast.source())),
            _ => None,
        }
    }
}

impl Visitor for NativeUsage<'_> {
    fn enter(&mut self, _id: NodeId, node: &Node) -> bool {
        let Some(ast) = self.ast else {
            return false;
        };

        match &node.kind {
            NodeKind::Identifier(identifier) => self.add_identifier(ast, identifier),
            NodeKind::Assignment(assignment) => self.add_write(ast, assignment.variable),
            NodeKind::Import(import) => self.add_write(ast, import.name),
            _ => {}
        }

        true
    }
}
