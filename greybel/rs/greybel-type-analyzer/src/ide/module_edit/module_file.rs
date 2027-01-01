use greybel_core::{Ast, IdentifierKind, NodeId, NodeKind, Span, UnaryOp};
use greybel_documents::{ImportKind, SourceFile, Uri};

use super::EditRefusal;
use crate::analyzer::Analyzer;
use crate::annotation::type_name_uses;
use crate::member_access::MemberAccess;

/// `#import name from "path"`.
#[derive(Debug, Clone, Copy)]
pub(in crate::ide) struct Binding<'w> {
    pub name: &'w str,
    pub path: &'w str,
    pub node: NodeId,
    pub target: SourceFile,
}

/// A file with the modules that it imports under a name.
#[derive(Debug, Clone)]
pub(in crate::ide) struct ImportingFile<'w> {
    pub file: SourceFile,
    pub uri: &'w Uri,
    pub ast: &'w Ast,
    pub bindings: Vec<Binding<'w>>,
}

impl<'w> ImportingFile<'w> {
    pub(in crate::ide) fn new(analyzer: Analyzer<'w>, file: SourceFile) -> Option<Self> {
        let db = analyzer.workspace().db();
        let ast = file.parse(db).ast()?;
        let links = file.links(db);
        let bindings = file
            .imports(db)
            .dependencies()
            .filter_map(|import| {
                let NodeKind::Import(node) = ast.kind(import.node) else {
                    return None;
                };
                let name = ast.text(node.name).filter(|name| !name.is_empty())?;

                Some(Binding {
                    name,
                    path: &import.target,
                    node: import.node,
                    target: *links.get(&import.target)?,
                })
            })
            .collect();

        Some(Self {
            file,
            uri: file.uri(db),
            ast,
            bindings,
        })
    }

    pub(in crate::ide) fn binding_of(&self, target: SourceFile) -> Option<&Binding<'w>> {
        self.bindings
            .iter()
            .find(|binding| binding.target == target)
    }

    pub(in crate::ide) fn binding_named(&self, name: &str) -> Option<&Binding<'w>> {
        self.bindings.iter().find(|binding| binding.name == name)
    }

    pub(in crate::ide) fn refusal(&self, span: Span, reason: impl Into<String>) -> EditRefusal {
        EditRefusal::in_file(self.uri, self.ast, span, reason)
    }

    /// The uses of the variable `name`, the name in an `#import` left out.
    pub(in crate::ide) fn variable_uses(&self, name: &str) -> impl Iterator<Item = Span> {
        self.ast.nodes().iter().filter_map(move |(id, node)| {
            let is_use = is_variable(self.ast, id)
                && self.ast.name(id) == Some(name)
                && !self
                    .bindings
                    .iter()
                    .any(|binding| contains(self.ast.span(binding.node), node.span));

            is_use.then_some(node.span)
        })
    }

    /// Whether a place that `is_counted` uses the module of `binding`, by its name or by one of the type names `types`
    /// that it declares.
    pub(in crate::ide) fn uses_binding(
        &self,
        binding: &Binding<'_>,
        types: &[&str],
        is_counted: impl Fn(Span) -> bool,
    ) -> bool {
        self.variable_uses(binding.name)
            .chain(type_name_uses(self.ast, binding.name))
            .chain(types.iter().flat_map(|name| type_name_uses(self.ast, name)))
            .any(is_counted)
    }
}

/// A file that declares one map, fills it and gives it away with `module.exports = Name` in its last statement.
#[derive(Debug, Clone)]
pub(in crate::ide) struct ModuleFile<'w> {
    pub source: ImportingFile<'w>,
    pub name: &'w str,
    /// The variable of `Name = {}`.
    pub declaration: NodeId,
    pub exports: NodeId,
}

impl<'w> ModuleFile<'w> {
    pub(in crate::ide) fn new(
        analyzer: Analyzer<'w>,
        file: SourceFile,
    ) -> Result<Self, EditRefusal> {
        let db = analyzer.workspace().db();
        let Some(source) = ImportingFile::new(analyzer, file) else {
            return Err(EditRefusal::new(format!(
                "{} can't be read",
                file.uri(db).label()
            )));
        };
        let ast = source.ast;

        for import in file.imports(db).iter() {
            let is_named = source
                .bindings
                .iter()
                .any(|binding| binding.node == import.node);

            if import.kind != ImportKind::Import || !is_named {
                return Err(source.refusal(
                    ast.span(import.node),
                    "a module that takes part in a move only has imports like `#import Name from \"path\"`",
                ));
            }
        }

        let exports = ast
            .body()
            .last()
            .and_then(|&statement| Some((statement, Analyzer::exports_variable(ast, statement)?)));
        let Some((exports, variable)) = exports else {
            let end = ast
                .body()
                .last()
                .map_or(Span::empty(0), |&last| Span::empty(ast.span(last).start));

            return Err(source.refusal(
                end,
                "the last statement of the file is not `module.exports = Name`",
            ));
        };
        let name = ast.name(variable).unwrap_or_default();
        let declarations: Vec<(NodeId, NodeId)> = ast
            .body()
            .iter()
            .filter_map(|&statement| match ast.kind(statement) {
                NodeKind::Assignment(assignment) => Some((assignment.variable, assignment.init)),
                _ => None,
            })
            .filter(|&(variable, _)| {
                matches!(ast.kind(variable), NodeKind::Identifier(_))
                    && ast.name(variable) == Some(name)
            })
            .collect();

        match declarations[..] {
            [(declaration, value)] if Self::is_map(ast, value) => Ok(Self {
                source,
                name,
                declaration,
                exports,
            }),
            [_, (again, _), ..] => Err(source.refusal(
                ast.span(again),
                format!("`{name}` is declared a second time"),
            )),
            _ => Err(source.refusal(
                ast.span(exports),
                format!("the file doesn't declare `{name} = {{}}`"),
            )),
        }
    }

    /// Whether a statement of the file can call a function while the module loads.
    pub(in crate::ide) fn runs_code(&self) -> bool {
        let ast = self.source.ast;
        let is_constant = |mut nodes: Vec<NodeId>| {
            while let Some(node) = nodes.pop() {
                match ast.kind(node) {
                    NodeKind::Function(_) => {}
                    NodeKind::Identifier(_) | NodeKind::Call(_) => return false,
                    _ => nodes.extend(ast.children(node)),
                }
            }

            true
        };

        ast.body()
            .iter()
            .filter(|&&statement| statement != self.exports)
            .any(|&statement| match ast.kind(statement) {
                NodeKind::Import(_) => false,
                NodeKind::Assignment(assignment) => !is_constant(vec![assignment.init]),
                _ => true,
            })
    }

    fn is_map(ast: &Ast, node: NodeId) -> bool {
        match ast.kind(node) {
            NodeKind::Map(_) => true,
            NodeKind::Unary(unary) => unary.operator == UnaryOp::New,
            _ => false,
        }
    }

    /// The accesses to members through the name of this module in `file`. A module with a `remove` or `hasIndex` of its
    /// own has calls that look like those of a map.
    pub(in crate::ide) fn accesses_in(
        &self,
        file: &ImportingFile<'w>,
    ) -> Vec<(MemberAccess, Span)> {
        let ast = file.ast;
        let module = self.name_in(file);

        ast.nodes()
            .iter()
            .filter(|(_, node)| match &node.kind {
                NodeKind::Call(call) => !ast
                    .name(call.base)
                    .is_some_and(|callee| self.defines(callee)),
                _ => true,
            })
            .filter_map(|(id, node)| Some((MemberAccess::from_node(ast, id)?, node.span)))
            .filter(|(access, _)| is_variable(ast, access.base) && ast.name(access.base) == module)
            .collect()
    }

    fn defines(&self, member: &str) -> bool {
        let ast = self.source.ast;

        ast.body().iter().any(|&statement| {
            let NodeKind::Assignment(assignment) = ast.kind(statement) else {
                return false;
            };

            matches!(ast.kind(assignment.variable), NodeKind::Member(access)
                if ast.name(access.base) == Some(self.name) && ast.name(access.identifier) == Some(member))
        })
    }

    /// The name under which `file` knows this module, if it does.
    pub(in crate::ide) fn name_in(&self, file: &ImportingFile<'w>) -> Option<&'w str> {
        if file.file == self.source.file {
            return Some(self.name);
        }

        file.binding_of(self.source.file)
            .map(|binding| binding.name)
    }
}

pub(in crate::ide) fn contains(outer: Span, inner: Span) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

/// Whether `node` is a written name of a variable, not of a member.
pub(in crate::ide) fn is_variable(ast: &Ast, node: NodeId) -> bool {
    matches!(
        ast.kind(node),
        NodeKind::Identifier(identifier) if identifier.kind != IdentifierKind::Property
    ) && !ast.span(node).is_empty()
}

/// The names that parameters, loops and assignments below `nodes` define.
pub(in crate::ide) fn defined_names(
    ast: &Ast,
    nodes: impl Iterator<Item = NodeId>,
) -> Vec<(&str, Span)> {
    nodes
        .filter_map(|node| {
            let definition = match ast.kind(node) {
                NodeKind::Identifier(identifier)
                    if matches!(
                        identifier.kind,
                        IdentifierKind::Argument | IdentifierKind::ForInVariable
                    ) =>
                {
                    node
                }
                NodeKind::Assignment(assignment) if is_variable(ast, assignment.variable) => {
                    assignment.variable
                }
                _ => return None,
            };

            Some((ast.name(definition)?, ast.span(definition)))
        })
        .collect()
}
