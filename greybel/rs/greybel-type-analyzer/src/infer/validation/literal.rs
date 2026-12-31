use greybel_core::syntax::greybel::{Enum, Switch};
use greybel_core::{Ast, LiteralValue, NodeId, NodeKind};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::diagnostic::DiagnosticKind;
use crate::infer::Inference;
use crate::infer::flow::KindSet;
use crate::model::{DocumentIndex, Site};
use crate::types::{LiteralType, Type, TypeId, TypeNotation, TypeTable};

#[derive(Default)]
pub(crate) struct LiteralTable {
    types: FxHashMap<(DocumentIndex, NodeId), Option<TypeId>>,
    constant_enums: FxHashSet<String>,
}

impl LiteralTable {
    fn literal_type(&mut self, types: &mut TypeTable, ast: &Ast, site: Site) -> Option<TypeId> {
        let NodeKind::Literal(literal) = ast.kind(site.node) else {
            return None;
        };
        let key = (site.document, site.node);

        if let Some(&ty) = self.types.get(&key) {
            return ty;
        }

        let literal_type = match &literal.value {
            LiteralValue::String(text) => {
                LiteralType::String(text.read(ast.source()).into_owned().into_boxed_str())
            }
            &LiteralValue::Number(value) => {
                LiteralType::from_number(if literal.has_negation { -value } else { value })
            }
            _ => {
                self.types.insert(key, None);

                return None;
            }
        };
        let ty = types.insert(Type::Literal(literal_type));

        self.types.insert(key, Some(ty));

        Some(ty)
    }
}

impl Inference<'_> {
    pub(crate) fn register_enum_type(&mut self, node: NodeId, enumeration: &Enum) {
        let ast = self.ast();
        let NodeKind::Assignment(assignment) = ast.kind(enumeration.assignment) else {
            return;
        };
        let (Some(name), NodeKind::Map(map)) =
            (ast.text(assignment.variable), ast.kind(assignment.init))
        else {
            return;
        };
        let values: Vec<NodeId> = ast
            .list(map.fields)
            .iter()
            .filter_map(|&field| match ast.kind(field) {
                NodeKind::MapEntry(entry) => Some(entry.value),
                _ => None,
            })
            .collect();
        let name = name.to_owned();

        if enumeration.constant {
            self.declarations
                .literals
                .constant_enums
                .insert(name.clone());
        }

        let literals: Vec<TypeId> = values
            .into_iter()
            .filter_map(|value| self.literal_type_of(value))
            .collect();
        let ty = self.types.union_all(literals);

        let site = self.position.site(node);

        if let Some(&id) = self.declarations.statement_types.get(&site) {
            self.declarations.enum_types.insert(id, ty);
        }
    }

    pub(crate) fn validate_constant_entry(&mut self, member: NodeId) {
        if self.declarations.literals.constant_enums.is_empty() {
            return;
        }

        let ast = self.ast();
        let NodeKind::Member(node) = ast.kind(member) else {
            return;
        };
        let (Some(name), Some(entry)) = (ast.text(node.base), ast.text(node.identifier)) else {
            return;
        };

        if matches!(ast.kind(node.base), NodeKind::Identifier(_))
            && self.declarations.literals.constant_enums.contains(name)
        {
            let message = format!("Cannot assign to const enum entry \"{name}.{entry}\".");

            self.report(DiagnosticKind::ConstAssignment, member, message);
        }
    }

    pub(crate) fn literal_type_of(&mut self, node: NodeId) -> Option<TypeId> {
        let ast = self.ast();

        self.declarations
            .literals
            .literal_type(&mut self.types, ast, self.position.site(node))
    }

    fn validate_case_values(&mut self, switch: &Switch, subject: &[TypeId]) {
        let is_concrete = |types: &crate::types::TypeTable, ty: TypeId| {
            !matches!(
                types.get(ty),
                Type::Any | Type::Unknown | Type::TypeParameter { .. }
            )
        };

        if subject.is_empty()
            || !subject
                .iter()
                .all(|&variant| is_concrete(&self.types, variant))
        {
            return;
        }

        let literal_subject = subject
            .iter()
            .all(|&variant| matches!(self.types.get(variant), Type::Literal(_)));
        let subject_kinds = subject.iter().fold(KindSet::NONE, |kinds, &variant| {
            kinds | KindSet::from_type(self.types.get(variant), self.program.api)
        });
        let values: Vec<NodeId> = switch
            .cases
            .iter()
            .filter(|case| !case.type_case)
            .flat_map(|case| case.values.clone())
            .collect();

        for value in values {
            let literal = self.literal_type_of(value);
            let impossible = match literal {
                Some(literal) if literal_subject => !subject.contains(&literal),
                Some(literal) => {
                    KindSet::from_type(self.types.get(literal), self.program.api) & subject_kinds
                        == KindSet::NONE
                }
                None => {
                    let Some(ty) = self.node_types.get(self.position.site(value)) else {
                        continue;
                    };
                    let variants: Vec<TypeId> = self.types.variants(ty).collect();

                    !variants.is_empty()
                        && variants
                            .iter()
                            .all(|&variant| is_concrete(&self.types, variant))
                        && variants.iter().all(|&variant| {
                            KindSet::from_type(self.types.get(variant), self.program.api)
                                & subject_kinds
                                == KindSet::NONE
                        })
                }
            };

            if impossible {
                let subject = self.types.union_all(subject.iter().copied());
                let notation = TypeNotation::new(&self.model, &self.types)
                    .qualify_for_document(self.position.document);
                let message = format!(
                    "The switch subject is {}, so this case never matches.",
                    notation.display(subject)
                );

                self.report(DiagnosticKind::ImpossibleCase, value, message);
            }
        }
    }

    pub(crate) fn validate_switch_cases(&mut self, node: NodeId, switch: &Switch) {
        if self.position.context.current.is_some() {
            return;
        }

        let subject = match self.node_types.get(self.position.site(switch.subject)) {
            Some(subject) => subject,
            None => self.infer_value(switch.subject),
        };
        let variants: Vec<TypeId> = self.types.variants(subject).collect();

        self.validate_case_values(switch, &variants);

        if switch.fallback.is_some()
            || variants.is_empty()
            || !variants
                .iter()
                .all(|&variant| matches!(self.types.get(variant), Type::Literal(_)))
        {
            return;
        }

        let cases: Vec<TypeId> = switch
            .cases
            .iter()
            .filter(|case| !case.type_case)
            .flat_map(|case| case.values.clone())
            .filter_map(|value| self.literal_type_of(value))
            .collect();
        let notation = TypeNotation::new(&self.model, &self.types)
            .qualify_for_document(self.position.document);
        let values_without_case: Vec<String> = variants
            .iter()
            .filter(|variant| !cases.contains(variant))
            .map(|&variant| notation.display(variant).to_string())
            .collect();

        if values_without_case.is_empty() {
            return;
        }

        self.report(
            DiagnosticKind::MissingCase,
            node,
            format!(
                "The switch has no case for {}.",
                values_without_case.join(", ")
            ),
        );
    }
}
