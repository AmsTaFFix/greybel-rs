use greybel_core::{Ast, BinaryOp, LiteralValue, NodeId, NodeKind};

use crate::diagnostic::DiagnosticKind;
use crate::infer::Inference;
use crate::infer::type_scope::format_list;
use crate::model::DocumentIndex;

const TYPEOF: &str = "typeof";

impl Inference<'_> {
    /// Reports ambiguous class names and API type names that differ from their `classID`.
    pub(crate) fn validate_typeof_tests(&mut self) {
        let mut reports = Vec::new();
        let mut impossible = Vec::new();

        for document in 0..self.program.documents.len() {
            let document =
                DocumentIndex::try_from(document).expect("value fits the target integer type");
            let ast = self.program.ast(document);

            for (_, data) in ast.nodes().iter() {
                let names: Vec<NodeId> = match &data.kind {
                    NodeKind::Binary(binary) => {
                        Self::typeof_test(ast, binary.operator, binary.left, binary.right)
                            .into_iter()
                            .collect()
                    }
                    NodeKind::ComparisonGroup(group) => {
                        match (&group.operators[..], ast.list(group.expressions)) {
                            (&[operator], &[left, right]) => {
                                Self::typeof_test(ast, operator, left, right)
                                    .into_iter()
                                    .collect()
                            }
                            _ => continue,
                        }
                    }
                    NodeKind::Switch(switch) if Self::is_typeof_call(ast, switch.subject) => switch
                        .cases
                        .iter()
                        .filter(|case| !case.type_case)
                        .flat_map(|case| case.values.iter().copied())
                        .collect(),
                    _ => continue,
                };

                for node in names {
                    let NodeKind::Literal(literal) = ast.kind(node) else {
                        continue;
                    };
                    let LiteralValue::String(text) = &literal.value else {
                        continue;
                    };
                    let name = ast.read(*text);

                    if let Some(class_id) = self.program.api.other_class_id(&name) {
                        let message = format!(
                            "typeof returns \"{class_id}\" for {name} objects, not \"{name}\"."
                        );

                        impossible.push((document, ast.span(node), message));
                        continue;
                    }

                    let classes = self.classes_of_name(&name);

                    if classes.len() < 2 {
                        continue;
                    }

                    let scope = self.model.type_scope();
                    let names: Vec<String> = classes
                        .iter()
                        .map(|&id| scope.qualified_name(document, id))
                        .collect();
                    let message = match &names[..] {
                        [first, second] => format!("typeof can't tell {first} from {second}."),
                        _ => format!("typeof can't tell {} apart.", format_list(&names, "and")),
                    };

                    reports.push((document, ast.span(node), message));
                }
            }
        }

        for (document, span, message) in reports {
            self.report_span(document, DiagnosticKind::AmbiguousTypeof, span, message);
        }

        for (document, span, message) in impossible {
            self.report_span(document, DiagnosticKind::ImpossibleTypeof, span, message);
        }
    }

    fn typeof_test(ast: &Ast, operator: BinaryOp, left: NodeId, right: NodeId) -> Option<NodeId> {
        if !matches!(operator, BinaryOp::Equal | BinaryOp::NotEqual) {
            return None;
        }

        if Self::is_typeof_call(ast, left) {
            Some(right)
        } else if Self::is_typeof_call(ast, right) {
            Some(left)
        } else {
            None
        }
    }

    fn is_typeof_call(ast: &Ast, node: NodeId) -> bool {
        let NodeKind::Call(call) = ast.kind(node) else {
            return false;
        };
        let NodeKind::Identifier(identifier) = ast.kind(call.base) else {
            return false;
        };

        call.arguments.len() == 1 && ast.resolve(identifier.name) == TYPEOF
    }
}
