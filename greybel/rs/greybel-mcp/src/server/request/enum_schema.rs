use std::collections::HashMap;

use rmcp::model::JsonObject;
use serde_json::{Map, Value};

/// Rewrites the string enums of a tool's input schema to plain `enum` lists inlined where they are used, so a client
/// that validates arguments names the allowed values (`expected inline or saved`) rather than the Rust type
/// (`Expected ImageDetail`). Each value's description is appended once to the description of the field that uses the
/// enum, whether directly, as its array's item schema or as an `anyOf` alternative to `null`; the enum type's own
/// description applies only to a field without one.
#[derive(Clone)]
pub(crate) struct EnumSchema {
    values: Vec<Value>,
    description: Option<String>,
    value_descriptions: String,
}

impl EnumSchema {
    pub(crate) fn rewrite(schema: &mut JsonObject) {
        let mut enums = HashMap::new();

        if let Some(Value::Object(definitions)) = schema.get_mut("$defs") {
            for (name, definition) in definitions.iter() {
                if let Some(definition) = definition.as_object().and_then(Self::read) {
                    enums.insert(name.clone(), definition);
                }
            }

            definitions.retain(|name, _| !enums.contains_key(name));
        }

        Self::rewrite_object(schema, &enums);

        if schema
            .get("$defs")
            .and_then(Value::as_object)
            .is_some_and(Map::is_empty)
        {
            schema.remove("$defs");
        }
    }

    fn read(schema: &JsonObject) -> Option<Self> {
        let alternatives = schema.get("oneOf")?.as_array()?;
        let mut values = Vec::new();
        let mut value_descriptions = Vec::new();

        for alternative in alternatives {
            let value = alternative.get("const")?.as_str()?;

            values.push(Value::from(value));

            if let Some(description) = alternative.get("description").and_then(Value::as_str) {
                value_descriptions.push(format!("`{value}`: {description}"));
            }
        }

        (!values.is_empty()).then(|| Self {
            values,
            description: schema
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_owned),
            value_descriptions: value_descriptions.join(" "),
        })
    }

    /// The enum a schema is: a reference to an enum definition, or an inline one.
    fn find(schema: &JsonObject, enums: &HashMap<String, Self>) -> Option<Self> {
        schema
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|reference| reference.strip_prefix("#/$defs/"))
            .and_then(|name| enums.get(name))
            .cloned()
            .or_else(|| Self::read(schema))
    }

    fn describe(&self, schema: &mut JsonObject) {
        let description = schema
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| self.description.clone());
        let description = match description {
            Some(description) if self.value_descriptions.is_empty() => description,
            Some(description) => format!("{description} {}", self.value_descriptions),
            None => self.value_descriptions.clone(),
        };

        if !description.is_empty() {
            schema.insert("description".to_owned(), Value::from(description));
        }
    }

    fn list_values(&self, schema: &mut JsonObject) {
        schema.remove("$ref");
        schema.remove("oneOf");
        schema.insert("type".to_owned(), Value::from("string"));
        schema.insert("enum".to_owned(), Value::Array(self.values.clone()));
    }

    /// The enum a field takes as its array's items or as an `anyOf` alternative, which then lists the values without
    /// a description of its own.
    fn rewrite_inner(schema: &mut JsonObject, enums: &HashMap<String, Self>) -> Option<Self> {
        let inner: Vec<&mut JsonObject> = match schema.get_mut("items") {
            Some(Value::Object(items)) => vec![items],
            _ => match schema.get_mut("anyOf") {
                Some(Value::Array(alternatives)) => alternatives
                    .iter_mut()
                    .filter_map(Value::as_object_mut)
                    .collect(),
                _ => Vec::new(),
            },
        };

        inner.into_iter().find_map(|inner| {
            let definition = Self::find(inner, enums)?;

            definition.list_values(inner);
            inner.remove("description");

            Some(definition)
        })
    }

    fn rewrite_object(schema: &mut JsonObject, enums: &HashMap<String, Self>) {
        if let Some(definition) = Self::find(schema, enums) {
            definition.describe(schema);
            definition.list_values(schema);
        } else if let Some(definition) = Self::rewrite_inner(schema, enums) {
            definition.describe(schema);
        }

        for value in schema.values_mut() {
            Self::rewrite_value(value, enums);
        }
    }

    fn rewrite_value(value: &mut Value, enums: &HashMap<String, Self>) {
        match value {
            Value::Object(object) => Self::rewrite_object(object, enums),
            Value::Array(items) => {
                for item in items {
                    Self::rewrite_value(item, enums);
                }
            }
            _ => {}
        }
    }
}
