use greybel_type_analyzer::{FunctionRef, Query, Type, TypeExpr, TypeId};

use crate::protocol::{Argument, Literal, TypePart, TypeText};

pub(crate) struct LibraryFunction {
    pub(crate) name: String,
    pub(crate) arguments: Vec<Argument>,
    pub(crate) returns: Vec<TypeText>,
    pub(crate) description: Option<String>,
    pub(crate) examples: Vec<String>,
    pub(crate) is_static: bool,
}

impl LibraryFunction {
    const SELF: &str = "self";

    pub(crate) fn read(query: &Query<'_>, name: &str, ty: TypeId) -> Option<Self> {
        let Type::Function(FunctionRef::Body(id)) = query.types().get(ty) else {
            return None;
        };
        let model = query.analysis().model();
        let data = model.function(*id);
        let doc = data.doc.as_deref();
        let parameters = match data.parameters.split_first() {
            Some((first, remainder)) if first.name == Self::SELF => remainder,
            _ => &data.parameters,
        };
        let arguments = parameters
            .iter()
            .map(|parameter| {
                let param_doc = doc.and_then(|doc| doc.param(&parameter.name));
                let default = parameter.default.as_deref().and_then(Self::parse_literal);

                Argument {
                    name: parameter.name.clone(),
                    optional: parameter.default.is_some()
                        || param_doc.is_some_and(|param_doc| param_doc.optional),
                    types: param_doc
                        .and_then(|param_doc| param_doc.ty.as_ref())
                        .map_or_else(
                            || Self::describe(query, model.slot_type(parameter.slot)),
                            TypeText::from_alternatives,
                        ),
                    default,
                }
            })
            .collect();
        let returns = doc.and_then(|doc| doc.returns.as_ref()).map_or_else(
            || Self::describe(query, model.slot_type(data.return_slot)),
            TypeText::from_alternatives,
        );
        let documentation = query.documentation(ty).unwrap_or_default();

        Some(Self {
            name: name.to_owned(),
            arguments,
            returns,
            description: documentation.description,
            examples: documentation.examples,
            is_static: false,
        })
    }

    pub(crate) fn describe(query: &Query<'_>, ty: TypeId) -> Vec<TypeText> {
        query
            .types()
            .variants(ty)
            .map(|variant| TypeText::from_display(&query.display(variant).to_string()))
            .collect()
    }

    fn parse_literal(text: &str) -> Option<Literal> {
        if let Ok(value) = text.parse::<f64>() {
            return Some(Literal::Number { value });
        }

        text.strip_prefix('"')
            .and_then(|text| text.strip_suffix('"'))
            .map(|value| Literal::String {
                value: value.replace("\"\"", "\""),
            })
    }
}

impl TypeText {
    pub(crate) fn from_name(name: &str) -> Self {
        Self {
            parts: vec![TypePart::Name {
                name: name.to_owned(),
            }],
        }
    }

    pub(crate) fn from_alternatives(expr: &TypeExpr) -> Vec<Self> {
        match expr {
            TypeExpr::Union(variants) => variants.iter().map(Self::from_type_expr).collect(),
            expr => vec![Self::from_type_expr(expr)],
        }
    }
}
