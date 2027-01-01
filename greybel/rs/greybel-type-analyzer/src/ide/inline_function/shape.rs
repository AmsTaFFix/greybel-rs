use greybel_core::{Ast, NodeId, NodeKind, UnaryOp};
use greybel_symbols::literals::NULL;

use super::FunctionUse;
use super::rendering::Renderer;

const NULL_TYPE: &str = "NilLiteral";

/// A node with what its children don't show. The nodes of a text in their order, parentheses left out, show which
/// operands each operator takes.
#[derive(Debug, PartialEq, Eq)]
pub struct ShapeNode {
    type_name: &'static str,
    text: String,
    child_count: usize,
}

impl ShapeNode {
    fn new(ast: &Ast, node: NodeId, name: Option<&str>, child_count: usize) -> Self {
        let text = match ast.kind(node) {
            NodeKind::Identifier(_) => name.or(ast.name(node)).unwrap_or_default().to_owned(),
            NodeKind::Literal(literal) => {
                let sign = if literal.has_negation { "-" } else { "" };

                format!("{sign}{}", ast.slice(ast.span(node)))
            }
            NodeKind::Unary(unary) => unary.operator.as_str().to_owned(),
            NodeKind::Binary(binary) => binary.operator.as_str().to_owned(),
            NodeKind::Logical(logical) => logical.operator.as_str().to_owned(),
            _ => String::new(),
        };

        Self {
            type_name: ast.kind(node).as_node().type_name(),
            text,
            child_count,
        }
    }
}

#[derive(Clone, Copy)]
enum Origin<'u> {
    File,
    /// The expression of the function in the place of a use.
    Expression(&'u FunctionUse),
}

pub fn code_shape(ast: &Ast) -> Vec<ShapeNode> {
    let mut shape = Vec::new();
    let mut stack = vec![ast.root()];

    while let Some(node) = stack.pop() {
        if let Some(inner) = unwrap(ast, node) {
            stack.push(inner);

            continue;
        }

        let children = ast.children(node);

        shape.push(ShapeNode::new(ast, node, None, children.len()));
        stack.extend(children.into_iter().rev());
    }

    join_signs(shape)
}

/// The shape that the file has to get: each use is the expression with the arguments in the place of the parameters, and
/// the statement `removed` is gone.
pub fn expected_shape(renderer: &Renderer<'_, '_>, removed: Option<NodeId>) -> Vec<ShapeNode> {
    let wrapper = renderer.wrapper;
    let (file_ast, wrapper_ast) = (renderer.file.ast, wrapper.member.module.source.ast);
    let mut shape = Vec::new();
    let mut stack = vec![(Origin::File, file_ast.root())];

    while let Some((origin, node)) = stack.pop() {
        let ast = match origin {
            Origin::File => file_ast,
            Origin::Expression(_) => wrapper_ast,
        };

        if let Some(inner) = unwrap(ast, node) {
            stack.push((origin, inner));

            continue;
        }

        let mut name = None;

        match origin {
            Origin::File => {
                if let Some(function_use) = renderer.use_at(node) {
                    stack.push((Origin::Expression(function_use), wrapper.expression));

                    continue;
                }
            }
            Origin::Expression(function_use) => {
                let value = match ast.kind(node) {
                    NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => {
                        unary.argument
                    }
                    _ => node,
                };

                if let Some(index) = wrapper.parameter_of(ast, value) {
                    if let Some(&argument) = function_use.arguments.get(index) {
                        stack.push((Origin::File, argument));
                    } else if let Some(default) = wrapper.parameters[index].default {
                        stack.push((origin, default));
                    } else {
                        shape.push(ShapeNode {
                            type_name: NULL_TYPE,
                            text: NULL.to_owned(),
                            child_count: 0,
                        });
                    }

                    continue;
                }

                name = renderer.module_name_at(node);
            }
        }

        let children: Vec<(Origin<'_>, NodeId)> = ast
            .children(node)
            .into_iter()
            .filter(|&child| Some(child) != removed)
            .map(|child| (origin, child))
            .collect();

        shape.push(ShapeNode::new(ast, node, name, children.len()));
        stack.extend(children.into_iter().rev());
    }

    join_signs(shape)
}

/// Writes a sign before a number in parentheses as the sign of the number, as the parser does without them.
fn join_signs(shape: Vec<ShapeNode>) -> Vec<ShapeNode> {
    let mut joined: Vec<ShapeNode> = Vec::with_capacity(shape.len());

    for mut node in shape {
        let is_number = ["NumericLiteral", "BooleanLiteral"].contains(&node.type_name);

        if is_number
            && !node.text.starts_with('-')
            && joined
                .pop_if(|last| {
                    last.type_name == "BinaryNegatedExpression"
                        && last.text == UnaryOp::Negate.as_str()
                })
                .is_some()
        {
            node.text.insert(0, '-');
        }

        joined.push(node);
    }

    joined
}

/// What stands in parentheses or is a statement of its own: a call is one with and without parentheses.
fn unwrap(ast: &Ast, node: NodeId) -> Option<NodeId> {
    match ast.kind(node) {
        NodeKind::Parenthesis(parenthesis) => Some(parenthesis.expression),
        NodeKind::CallStatement(statement) => Some(statement.expression),
        _ => None,
    }
}
