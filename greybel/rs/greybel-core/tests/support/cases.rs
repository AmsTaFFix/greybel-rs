use std::collections::BTreeMap;

use greybel_core::{Ast, ColumnSettings, Dialect, NodeId, ParserOptions, Version};
use greybel_symbols::names::UNNAMED_SOURCE;
use serde::Serialize;
use serde_json::Value;
use support::outputs::{DialectSetup, read_columns, run_lexer, run_parser};

use crate::support;

#[derive(Serialize)]
pub struct Case {
    pub input: Value,
    pub output: Value,
}

pub const MINISCRIPT: DialectSetup = DialectSetup {
    name: "miniscript",
    options: |_| ParserOptions {
        version: Version::V1_6,
        ..ParserOptions::new(Dialect::MiniScript)
    },
    extra_outputs: |_, _| BTreeMap::new(),
};

pub const GREYBEL: DialectSetup = DialectSetup {
    name: "greybel",
    options: |case| create_case_options(Dialect::Greybel, case),
    extra_outputs: collect_greybel_extras,
};

pub const GREYSCRIPT: DialectSetup = DialectSetup {
    name: "greyscript",
    options: |case| create_case_options(Dialect::GreyScript, case),
    extra_outputs: collect_greyscript_extras,
};

pub fn create_case_options(dialect: Dialect, case: &Value) -> ParserOptions {
    let environment = case["env"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, value)| {
            let value = value.as_str().unwrap_or_default().to_owned();

            (name.clone(), value)
        })
        .collect();

    ParserOptions {
        filename: case["filename"]
            .as_str()
            .unwrap_or(UNNAMED_SOURCE)
            .to_owned(),
        environment,
        ..ParserOptions::new(dialect)
    }
}

pub fn dump(ast: &Ast, ids: &[NodeId], columns: ColumnSettings) -> Vec<String> {
    ids.iter().map(|&id| ast.dump(id, columns)).collect()
}

pub fn collect_greybel_extras(ast: &Ast, columns: ColumnSettings) -> BTreeMap<String, Vec<String>> {
    BTreeMap::from([
        ("imports".to_owned(), dump(ast, &ast.imports, columns)),
        ("includes".to_owned(), dump(ast, &ast.includes, columns)),
        ("injects".to_owned(), dump(ast, &ast.injects, columns)),
    ])
}

pub fn collect_greyscript_extras(
    ast: &Ast,
    columns: ColumnSettings,
) -> BTreeMap<String, Vec<String>> {
    let mut extra_outputs = collect_greybel_extras(ast, columns);

    extra_outputs.insert(
        "nativeImports".to_owned(),
        dump(ast, &ast.native_imports, columns),
    );

    extra_outputs
}

pub fn read_inputs(dialect: &DialectSetup) -> Vec<Value> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(dialect.name)
        .join("inputs.json");
    let text = std::fs::read_to_string(&path).expect("inputs readable");

    serde_json::from_str(&text).expect("inputs are valid JSON")
}

pub fn build_outputs(dialect: &DialectSetup) -> (Vec<Case>, Vec<Case>) {
    read_inputs(dialect)
        .into_iter()
        .map(|input| {
            let output = if input["kind"] == "lexer" {
                let content = input["content"].as_str().expect("content");
                let grammar = (dialect.options)(&input).grammar();
                let unsafe_mode = input["unsafe"].as_bool().unwrap_or(false);

                run_lexer(content, grammar, read_columns(&input), unsafe_mode)
            } else {
                run_parser(&input, dialect)
            };

            Case { input, output }
        })
        .partition(|case| case.input["kind"] == "lexer")
}
