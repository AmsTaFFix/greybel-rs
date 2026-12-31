use meta_utils::TypeMeta;
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Serialize)]
pub struct Case<'i> {
    pub input: &'i Value,
    pub output: Value,
}

pub fn read_inputs(name: &str) -> Vec<Value> {
    let inputs: Value =
        serde_json::from_str(include_str!("../fixtures/inputs.json")).expect("valid inputs");

    inputs[name].as_array().expect("a list of inputs").clone()
}

pub fn format_outcome<E: std::fmt::Display>(parse_result: Result<TypeMeta, E>) -> Value {
    match parse_result {
        Ok(meta) => json!({ "string": meta.to_string(), "json": meta }),
        Err(error) => json!({ "error": error.to_string() }),
    }
}
