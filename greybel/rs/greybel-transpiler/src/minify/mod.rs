mod literals;
mod natives;

use greybel_core::lexer::{KEYWORDS, Keyword};
use greybel_core::syntax::Literal;
use greybel_core::{Ast, Atom, NodeId, NodeKind};
use greybel_symbols::names::{LOCALS, OUTER, SELF, SUPER};
use greybel_symbols::types::{FUNC_REF, LIST, MAP, NUMBER, STRING};
use literals::LiteralTable;
use natives::NativeAliasTable;

use crate::bundle::{RUNTIME_NAMES, multiline_string_helper};
use crate::emit::LineBreakStyle;
use crate::names::{Charset, NameTable};
use crate::options::TranspileOptions;

const RESERVED_NAMES: &[&str] = &[
    LOCALS, OUTER, SELF, SUPER, STRING, LIST, MAP, NUMBER, FUNC_REF,
];

#[derive(Debug, Clone)]
pub struct Minification {
    variables: NameTable,
    literals: LiteralTable,
    native_alias_table: NativeAliasTable,
}

impl Minification {
    #[must_use]
    pub fn analyze(asts: &[&Ast], options: &TranspileOptions) -> Self {
        let forbidden_names = RESERVED_NAMES
            .iter()
            .copied()
            .chain(KEYWORDS.iter().map(|keyword| keyword.as_str()))
            .chain([Keyword::End.as_str()])
            .chain(options.excluded_names.iter().map(String::as_str))
            .chain(options.native_functions.iter().map(String::as_str));
        let names: Vec<&str> = asts
            .iter()
            .flat_map(|ast| Self::collect_variable_names(ast))
            .collect();
        let mut variables = NameTable::with_capacity(
            Charset::build_variable_charset(options.obfuscation).chars(),
            RUNTIME_NAMES.len() + names.len(),
        )
        .forbid(forbidden_names);

        for name in RUNTIME_NAMES.iter().copied().chain(names) {
            variables.insert(name);
        }

        let literal_count = asts.iter().map(|ast| ast.literals.len()).sum();
        let mut literals = LiteralTable::with_capacity(literal_count);

        for ast in asts {
            for &id in &ast.literals {
                if let NodeKind::Literal(literal) = ast.kind(id) {
                    literals.add(literal, ast.text(id).unwrap_or_default(), &mut variables);
                }
            }
        }

        variables.insert(multiline_string_helper(options));

        let native_alias_table = if options.aliases_natives() {
            NativeAliasTable::from_asts(
                asts,
                &options.native_functions,
                &options.excluded_names,
                &mut variables,
            )
        } else {
            NativeAliasTable::default()
        };

        Self {
            variables,
            literals,
            native_alias_table,
        }
    }

    #[must_use]
    pub fn rename<'a>(&'a self, name: &'a str) -> &'a str {
        self.variables.alias(name).unwrap_or(name)
    }

    #[must_use]
    pub fn native_alias(&self, name: &str) -> Option<&str> {
        self.native_alias_table.alias(name)
    }

    pub fn native_aliases(&self) -> impl Iterator<Item = (&str, &str)> {
        self.native_alias_table.entries()
    }

    #[must_use]
    pub fn hoisted_variable(&self, literal: &Literal, source: &str) -> Option<&str> {
        self.literals.hoisted_variable(literal, source)
    }

    pub fn hoisted_literals<'a>(
        &'a self,
        line_breaks: LineBreakStyle<'a>,
    ) -> impl Iterator<Item = (&'a str, String)> {
        self.literals.hoisted_entries(line_breaks)
    }

    fn collect_variable_names(ast: &Ast) -> impl Iterator<Item = &str> {
        let scopes = std::iter::once(ast.scope()).chain(ast.scopes.iter().filter_map(|&scope| {
            ast.kind(scope)
                .as_node()
                .as_scope()
                .map(|scope| scope.scope())
        }));
        let mut atom_flags = vec![false; ast.nodes().atoms().len()];

        scopes
            .flat_map(|scope| ast.list(scope.namespaces).iter().copied())
            .filter_map(|id| Self::identifier_atom(ast, id))
            .filter(move |atom| !std::mem::replace(&mut atom_flags[atom.index()], true))
            .map(|atom| ast.resolve(atom))
    }

    fn identifier_atom(ast: &Ast, id: NodeId) -> Option<Atom> {
        match ast.kind(id) {
            NodeKind::Identifier(identifier) => Some(identifier.name),
            NodeKind::Member(member) => Self::identifier_atom(ast, member.identifier),
            _ => None,
        }
    }
}
