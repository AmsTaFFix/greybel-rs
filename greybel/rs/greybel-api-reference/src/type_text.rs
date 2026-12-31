use greybel_type_analyzer::TypeExpr;
use meta_utils::{ArgumentDefault, BaseType, TypeMeta, Variation};

use crate::protocol::{Literal, TypePart, TypeText};

impl TypeText {
    /// Converts `type_meta` to display text and separates names from punctuation for links and styles.
    pub(crate) fn from_type_meta(type_meta: &TypeMeta) -> Self {
        let mut parts = Vec::new();

        Self::write(type_meta, &mut parts);

        Self { parts }
    }

    pub(crate) fn from_type_expr(expr: &TypeExpr) -> Self {
        let mut parts = Vec::new();

        Self::write_expr(expr, &mut parts);

        Self { parts }
    }

    pub(crate) fn from_display(text: &str) -> Self {
        let mut parts = Vec::new();
        let mut remainder = text;

        while let Some(start) = remainder.find(Self::is_name_char) {
            let end = remainder[start..]
                .find(|character| !Self::is_name_char(character))
                .map_or(remainder.len(), |length| start + length);

            if start > 0 {
                Self::text(&remainder[..start], &mut parts);
            }

            parts.push(TypePart::Name {
                name: remainder[start..end].to_owned(),
            });
            remainder = &remainder[end..];
        }

        if !remainder.is_empty() {
            Self::text(remainder, &mut parts);
        }

        Self { parts }
    }

    #[must_use]
    pub fn to_text(&self) -> String {
        self.parts
            .iter()
            .map(|part| match part {
                TypePart::Text { text } => text.as_str(),
                TypePart::Name { name } => name.as_str(),
            })
            .collect()
    }

    /// Joins union alternatives as `a | b`; an empty type list becomes `null`.
    pub(crate) fn format_union(types: &[Self]) -> String {
        if types.is_empty() {
            return "null".to_owned();
        }

        types
            .iter()
            .map(Self::to_text)
            .collect::<Vec<_>>()
            .join(" | ")
    }

    pub(crate) fn join_union(types: &[Self]) -> Self {
        let mut parts = Vec::new();

        for (index, ty) in types.iter().enumerate() {
            if index > 0 {
                Self::text(" | ", &mut parts);
            }

            parts.extend(ty.parts.iter().cloned());
        }

        if parts.is_empty() {
            parts.push(TypePart::Name {
                name: "null".to_owned(),
            });
        }

        Self { parts }
    }

    fn write(type_meta: &TypeMeta, parts: &mut Vec<TypePart>) {
        match type_meta {
            TypeMeta::Name(name) => parts.push(TypePart::Name { name: name.clone() }),
            TypeMeta::List(value) => {
                Self::name(BaseType::List, parts);
                Self::text("<", parts);
                Self::write(value, parts);
                Self::text(">", parts);
            }
            TypeMeta::Map { key, value } => {
                Self::name(BaseType::Map, parts);
                Self::text("<", parts);
                Self::write(key, parts);
                Self::text(",", parts);
                Self::write(value, parts);
                Self::text(">", parts);
            }
            TypeMeta::Union(variants) => {
                for (position, variant) in variants.iter().enumerate() {
                    if position > 0 {
                        Self::text(" | ", parts);
                    }

                    Self::write(variant, parts);
                }
            }
        }
    }

    fn write_expr(expr: &TypeExpr, parts: &mut Vec<TypePart>) {
        match expr {
            TypeExpr::Name { name, arguments } => {
                parts.push(TypePart::Name { name: name.clone() });

                if !arguments.is_empty() {
                    Self::text("<", parts);
                    Self::write_list(arguments, ",", parts);
                    Self::text(">", parts);
                }
            }
            TypeExpr::Union(variants) => Self::write_list(variants, "|", parts),
            TypeExpr::Tuple(elements) => {
                Self::text("[", parts);
                Self::write_list(elements, ", ", parts);
                Self::text("]", parts);
            }
            TypeExpr::Literal(_) | TypeExpr::Guard { .. } | TypeExpr::Function { .. } => {
                Self::text(&expr.to_string(), parts);
            }
        }
    }

    fn write_list(exprs: &[TypeExpr], separator: &str, parts: &mut Vec<TypePart>) {
        for (index, expr) in exprs.iter().enumerate() {
            if index > 0 {
                Self::text(separator, parts);
            }

            Self::write_expr(expr, parts);
        }
    }

    const fn is_name_char(character: char) -> bool {
        character.is_ascii_alphanumeric() || character == '_'
    }

    fn name(base: BaseType, parts: &mut Vec<TypePart>) {
        parts.push(TypePart::Name {
            name: base.as_str().to_owned(),
        });
    }

    fn text(text: &str, parts: &mut Vec<TypePart>) {
        parts.push(TypePart::Text {
            text: text.to_owned(),
        });
    }
}

impl Literal {
    /// Formats a GreyScript literal, doubling quotes inside strings.
    #[must_use]
    pub fn to_text(&self) -> String {
        match self {
            Self::String { value } => format!("\"{}\"", value.replace('"', "\"\"")),
            Self::Number { value } => value.to_string(),
        }
    }
}

impl From<&ArgumentDefault> for Literal {
    fn from(default: &ArgumentDefault) -> Self {
        match default {
            ArgumentDefault::String(value) => Self::String {
                value: value.clone(),
            },
            ArgumentDefault::Number(value) => Self::Number { value: *value },
        }
    }
}

impl From<&Variation> for Literal {
    fn from(variation: &Variation) -> Self {
        match variation {
            Variation::Text(value) => Self::String {
                value: value.clone(),
            },
            Variation::Number(value) => Self::Number { value: *value },
        }
    }
}
