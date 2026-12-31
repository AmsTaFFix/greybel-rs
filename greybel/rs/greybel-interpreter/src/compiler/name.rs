use std::collections::HashMap;

use greybel_core::{Ast, ColumnSettings, NodeId, NodeKind};

pub struct FunctionAssignment {
    pub function: NodeId,
    pub name: String,
}

impl FunctionAssignment {
    #[must_use]
    pub fn find(ast: &Ast, variable: NodeId, init: NodeId) -> Option<Self> {
        let function = Self::skip_parentheses(ast, init);

        if !matches!(ast.kind(function), NodeKind::Function(_)) {
            return None;
        }

        Some(Self {
            function,
            name: Self::resolve_name(ast, variable)?,
        })
    }

    fn skip_parentheses(ast: &Ast, mut id: NodeId) -> NodeId {
        while let NodeKind::Parenthesis(node) = ast.kind(id) {
            id = node.expression;
        }

        id
    }

    fn resolve_name(ast: &Ast, target: NodeId) -> Option<String> {
        let target = Self::skip_parentheses(ast, target);

        match ast.kind(target) {
            NodeKind::Identifier(_) => ast.name(target).map(str::to_owned),
            NodeKind::Member(node) => {
                let mut name = Self::resolve_name(ast, node.base)?;

                name.push('.');
                name.push_str(ast.name(node.identifier)?);

                Some(name)
            }
            _ => None,
        }
    }
}

pub struct FunctionNameTable {
    functions: Vec<FunctionName>,
}

struct FunctionName {
    first_line: u32,
    last_line: u32,
    name: Option<String>,
}

impl FunctionNameTable {
    #[must_use]
    pub fn new(ast: &Ast) -> Self {
        let descendants = ast.descendants(ast.root()).collect::<Vec<_>>();
        let names = descendants
            .iter()
            .filter_map(|&id| match ast.kind(id) {
                NodeKind::Assignment(node) => {
                    FunctionAssignment::find(ast, node.variable, node.init)
                        .map(|assignment| (assignment.function, assignment.name))
                }
                _ => None,
            })
            .collect::<HashMap<_, _>>();
        let functions = descendants
            .into_iter()
            .filter(|&id| matches!(ast.kind(id), NodeKind::Function(_)))
            .map(|id| {
                let span = ast.span(id);
                let first_line = ast
                    .lines()
                    .position(span.start, ColumnSettings::default())
                    .line;
                let last_line = ast
                    .lines()
                    .position(span.end, ColumnSettings::default())
                    .line;

                FunctionName {
                    first_line,
                    last_line,
                    name: names.get(&id).cloned(),
                }
            })
            .collect();

        Self { functions }
    }

    /// `None` is top level; `Some(None)` is an anonymous function.
    #[must_use]
    pub fn name_at(&self, line: u32) -> Option<Option<&str>> {
        self.functions
            .iter()
            .filter(|function| function.first_line <= line && line <= function.last_line)
            .min_by_key(|function| function.last_line - function.first_line)
            .map(|function| function.name.as_deref())
    }
}
