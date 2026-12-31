use std::fmt::Write as _;

use rmcp::model::JsonObject;
use serde_json::Value;

/// Rejects arguments a tool's input schema doesn't declare, at any depth, so a misspelled field such as `at_ms`
/// fails instead of taking its default.
pub(crate) struct ArgumentCheck<'a> {
    schema: &'a JsonObject,
}

impl<'a> ArgumentCheck<'a> {
    pub(crate) const fn new(schema: &'a JsonObject) -> Self {
        Self { schema }
    }

    pub(crate) fn verify(&self, arguments: &JsonObject) -> Result<(), String> {
        self.verify_object(self.schema, arguments, "")
    }

    /// Clients such as OpenCode drop undeclared fields of an object with `additionalProperties: false` before
    /// sending them, so the server never sees them; `verify` rejects them by the declared properties instead.
    pub(crate) fn open_objects(schema: &mut JsonObject) {
        if schema.get("additionalProperties") == Some(&Value::Bool(false)) {
            schema.remove("additionalProperties");
        }

        for value in schema.values_mut() {
            Self::open_value(value);
        }
    }

    fn open_value(value: &mut Value) {
        match value {
            Value::Object(object) => Self::open_objects(object),
            Value::Array(items) => items.iter_mut().for_each(Self::open_value),
            _ => {}
        }
    }

    fn verify_value(
        &self,
        schema: &'a JsonObject,
        value: &Value,
        path: &str,
    ) -> Result<(), String> {
        match value {
            Value::Object(object) => self.verify_object(schema, object, path),
            Value::Array(items) => {
                let Some(item_schema) = self.resolve_items(schema) else {
                    return Ok(());
                };

                items.iter().enumerate().try_for_each(|(index, item)| {
                    self.verify_value(item_schema, item, &format!("{path}[{index}]"))
                })
            }
            _ => Ok(()),
        }
    }

    fn verify_object(
        &self,
        schema: &'a JsonObject,
        object: &JsonObject,
        path: &str,
    ) -> Result<(), String> {
        let alternatives = self.resolve_alternatives(schema);

        if alternatives.iter().any(|alternative| {
            alternative
                .get("additionalProperties")
                .is_some_and(|value| value != &Value::Bool(false))
        }) {
            return Ok(());
        }

        let properties: Vec<&'a JsonObject> = alternatives
            .iter()
            .filter_map(|alternative| alternative.get("properties").and_then(Value::as_object))
            .collect();

        if properties.is_empty() {
            return Ok(());
        }

        for (name, value) in object {
            let child_path = if path.is_empty() {
                name.clone()
            } else {
                format!("{path}.{name}")
            };
            let Some(field_schema) = properties
                .iter()
                .find_map(|table| table.get(name).and_then(Value::as_object))
            else {
                let mut names: Vec<String> = properties
                    .iter()
                    .flat_map(|table| table.keys().map(|name| format!("`{name}`")))
                    .collect();

                names.sort_unstable();
                names.dedup();

                let mut message = format!(
                    "`{child_path}` isn't a parameter; {} takes {}.",
                    Self::describe_owner(object, path),
                    names.join(", ")
                );

                if !path.is_empty() && self.has_top_level(name) {
                    let _ = write!(
                        message,
                        " `{name}` is a parameter of the tool, not of `{path}`: give it at the top level."
                    );
                }

                return Err(message);
            };

            self.verify_value(field_schema, value, &child_path)?;
        }

        Ok(())
    }

    fn describe_owner(object: &JsonObject, path: &str) -> String {
        if path.is_empty() {
            return "the tool".to_owned();
        }

        match object.get("name").and_then(Value::as_str) {
            Some(name) if path.ends_with(']') => format!("`{path}` ({name:?})"),
            _ => format!("`{path}`"),
        }
    }

    fn has_top_level(&self, name: &str) -> bool {
        self.resolve_alternatives(self.schema)
            .iter()
            .any(|alternative| {
                alternative
                    .get("properties")
                    .and_then(Value::as_object)
                    .is_some_and(|properties| properties.contains_key(name))
            })
    }

    fn resolve_items(&self, schema: &'a JsonObject) -> Option<&'a JsonObject> {
        self.resolve_alternatives(schema)
            .into_iter()
            .find_map(|alternative| alternative.get("items").and_then(Value::as_object))
            .map(|items| self.resolve_reference(items))
    }

    fn resolve_alternatives(&self, schema: &'a JsonObject) -> Vec<&'a JsonObject> {
        let schema = self.resolve_reference(schema);
        let mut alternatives = vec![schema];

        for keyword in ["anyOf", "oneOf", "allOf"] {
            if let Some(Value::Array(list)) = schema.get(keyword) {
                alternatives.extend(
                    list.iter()
                        .filter_map(Value::as_object)
                        .flat_map(|alternative| self.resolve_alternatives(alternative)),
                );
            }
        }

        alternatives
    }

    fn resolve_reference(&self, schema: &'a JsonObject) -> &'a JsonObject {
        schema
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|reference| reference.strip_prefix("#/$defs/"))
            .and_then(|name| self.schema.get("$defs")?.get(name)?.as_object())
            .map_or(schema, |target| self.resolve_reference(target))
    }
}
