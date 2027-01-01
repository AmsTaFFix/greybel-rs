use greybel_core::{Ast, NodeId, NodeKind};
use greybel_documents::SourceFile;
use greybel_symbols::names::{LOCALS, OUTER, SELF, SUPER};
use rustc_hash::FxHashMap;

use crate::analyzer::Analyzer;
use crate::annotation::TypeExpr;
use crate::database::CommentSource;
use crate::ide::module_edit::{
    ImportingFile, ModuleMember, Result, contains, defined_names, is_variable,
};
use crate::member_access::MemberAccess;
use crate::types::Type;

#[derive(Debug, Clone)]
pub struct Parameter<'w> {
    pub name: &'w str,
    /// Its default value, without which an argument that is left out is null.
    pub default: Option<NodeId>,
}

/// A module that the expression names.
#[derive(Debug, Clone)]
pub struct NamedModule<'w> {
    pub name: &'w str,
    pub target: SourceFile,
    pub path: Option<&'w str>,
}

/// A member `Name.member = function(...)` with nothing in its body but an expression.
pub struct Wrapper<'w> {
    pub member: ModuleMember<'w>,
    pub function: NodeId,
    pub parameters: Vec<Parameter<'w>>,
    pub expression: NodeId,
    pub parents: FxHashMap<NodeId, NodeId>,
    pub has_result: bool,
    pub modules: Vec<NamedModule<'w>>,
    /// The names of the expression that its file doesn't define, such as those of the game.
    pub free_names: Vec<&'w str>,
}

impl<'w> Wrapper<'w> {
    pub fn new(analyzer: Analyzer<'w>, member: ModuleMember<'w>) -> Result<Self> {
        let source = member.module.source.clone();
        let ast = source.ast;
        let refuse = |node: NodeId, reason: &str| Err(source.refusal(ast.span(node), reason));
        let function = match ast.kind(member.statement) {
            NodeKind::Assignment(assignment) => assignment.init,
            _ => member.statement,
        };
        let NodeKind::Function(declaration) = ast.kind(function) else {
            return refuse(member.key, "the member is no function");
        };
        let (expression, has_result) = match ast.list(declaration.body) {
            &[statement] => match ast.kind(statement) {
                NodeKind::Return(result) => match result.argument {
                    Some(expression) => (expression, true),
                    None => return refuse(statement, "the function returns nothing"),
                },
                NodeKind::CallStatement(call) => (call.expression, false),
                NodeKind::Call(_) | NodeKind::Member(_) | NodeKind::Identifier(_) => {
                    (statement, false)
                }
                _ => {
                    return refuse(
                        statement,
                        "the body is neither one `return` of an expression nor one call",
                    );
                }
            },
            _ => return refuse(member.key, "the body has more or less than one statement"),
        };

        if let Some(comment) = ast
            .comments
            .iter()
            .find(|comment| contains(ast.span(function), comment.span))
        {
            return Err(source.refusal(comment.span, "a comment stands in the function"));
        }

        let mut parameters = Vec::new();

        for &parameter in ast.list(declaration.parameters) {
            let (name, default) = match ast.kind(parameter) {
                NodeKind::Assignment(assignment) => (assignment.variable, Some(assignment.init)),
                _ => (parameter, None),
            };
            let Some(name) = ast.name(name) else {
                return refuse(parameter, "the parameter has no name");
            };

            parameters.push(Parameter { name, default });
        }

        let mut wrapper = Self {
            function,
            expression: MemberAccess::strip_parentheses(ast, expression),
            parents: parents_below(ast, expression),
            has_result,
            parameters,
            modules: Vec::new(),
            free_names: Vec::new(),
            member,
        };

        wrapper.check_documentation(analyzer)?;
        wrapper.read_names(&source)?;

        Ok(wrapper)
    }

    fn check_documentation(&self, analyzer: Analyzer<'w>) -> Result<()> {
        let source = &self.member.module.source;
        let blocks = &source.file.comments(analyzer.workspace().db()).blocks;
        let guard = blocks.iter().find(|block| {
            block.spans.iter().any(|&span| self.member.contains(span))
                && matches!(block.doc.returns, Some(TypeExpr::Guard { .. }))
        });

        match guard.and_then(|block| block.spans.first()) {
            Some(&span) => Err(source.refusal(
                span,
                "a call of the function tells the type of its argument",
            )),
            None => Ok(()),
        }
    }

    /// Without the function a caller no longer knows the type that its comment names.
    pub fn check_type(&self, analyzer: Analyzer<'w>) -> Result<()> {
        let source = &self.member.module.source;
        let blocks = &source.file.comments(analyzer.workspace().db()).blocks;
        let has_type = blocks.iter().any(|block| {
            block.spans.iter().any(|&span| self.member.contains(span))
                && block.doc.returns.is_some()
        });
        let Some(analysis) = analyzer.file_analysis(source.file).filter(|_| has_type) else {
            return Ok(());
        };
        let types = analysis.types();
        let is_known = analysis
            .document(source.file)
            .and_then(|document| analysis.node_type(document, self.expression))
            .is_some_and(|ty| {
                types
                    .variants(ty)
                    .all(|variant| !matches!(types.get(variant), Type::Unknown | Type::Any))
            });

        if is_known {
            Ok(())
        } else {
            Err(source.refusal(
                source.ast.span(self.expression),
                "only the comment of the function tells the type of its result",
            ))
        }
    }

    fn read_names(&mut self, source: &ImportingFile<'w>) -> Result<()> {
        let ast = source.ast;
        let file_variables = defined_names(ast, ast.body().iter().copied());

        for node in ast.descendants(self.expression) {
            let span = ast.span(node);

            match ast.kind(node) {
                NodeKind::Function(_) => {
                    return Err(source.refusal(span, "the expression has a function of its own"));
                }
                NodeKind::TypeAssertion(_) => {
                    return Err(source.refusal(span, "the expression names a type"));
                }
                NodeKind::Call(call) if self.parameter_of(ast, call.base).is_some() => {
                    return Err(source.refusal(span, "the function calls its parameter"));
                }
                _ => {}
            }

            if !is_variable(ast, node) || self.parameter_of(ast, node).is_some() {
                continue;
            }

            let name = ast.name(node).unwrap_or_default();

            if [SELF, SUPER, OUTER, LOCALS].contains(&name) {
                return Err(source.refusal(span, format!("the function uses `{name}`")));
            }

            let module = if name == self.member.module.name {
                Some(NamedModule {
                    name,
                    target: source.file,
                    path: None,
                })
            } else {
                source.binding_named(name).map(|binding| NamedModule {
                    name: binding.name,
                    target: binding.target,
                    path: Some(binding.path),
                })
            };

            if let Some(module) = module {
                if !self
                    .modules
                    .iter()
                    .any(|known| known.target == module.target)
                {
                    self.modules.push(module);
                }
            } else if file_variables.iter().any(|&(variable, _)| variable == name) {
                return Err(source.refusal(
                    span,
                    format!("the function uses `{name}`, a variable of its file"),
                ));
            } else if !self.free_names.contains(&name) {
                self.free_names.push(name);
            }
        }

        Ok(())
    }

    pub fn parameter_of(&self, ast: &Ast, node: NodeId) -> Option<usize> {
        if !is_variable(ast, node) {
            return None;
        }

        let name = ast.name(node)?;

        self.parameters
            .iter()
            .position(|parameter| parameter.name == name)
    }

    pub fn module_of(&self, name: &str) -> Option<&NamedModule<'w>> {
        self.modules.iter().find(|module| module.name == name)
    }

    pub fn is_call(&self) -> bool {
        matches!(
            self.member.module.source.ast.kind(self.expression),
            NodeKind::Call(_)
        )
    }

    /// The names of the expression as `file` writes them.
    pub fn names_in(&self, file: &ImportingFile<'w>) -> Vec<&'w str> {
        let modules = self.modules.iter().map(|module| {
            file.binding_of(module.target)
                .map_or(module.name, |binding| binding.name)
        });

        modules.chain(self.free_names.iter().copied()).collect()
    }
}

/// The parents of the nodes below `root`.
pub fn parents_below(ast: &Ast, root: NodeId) -> FxHashMap<NodeId, NodeId> {
    let mut parents = FxHashMap::default();

    for node in ast.descendants(root) {
        ast.visit_children(node, |child| {
            parents.entry(child).or_insert(node);
        });
    }

    parents
}
