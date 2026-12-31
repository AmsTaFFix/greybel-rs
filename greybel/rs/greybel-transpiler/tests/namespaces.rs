use greybel_transpiler::names::{Charset, NameTable};
use serde_json::{Value, json};

use crate::support::extract_strings;

/// Snapshots were recorded from the TypeScript generator.
#[test]
fn should_give_names_in_sequence() {
    let inputs: Value = serde_json::from_str(include_str!("fixtures/greybel/name-sequences.json"))
        .expect("valid inputs");
    let inputs = inputs.as_array().expect("array of sequences");

    let given: Vec<Value> = inputs
        .iter()
        .map(|input| {
            let obfuscation = input["obfuscation"].as_bool().expect("bool");
            let forbidden_names = extract_strings(&input["forbidden"]).into_iter().flatten();
            let mut table = NameTable::new(Charset::build_variable_charset(obfuscation).chars())
                .forbid(forbidden_names);
            let sequence: Vec<String> = extract_strings(&input["sequence"])
                .into_iter()
                .flatten()
                .collect();

            for original_name in &sequence {
                table.create(original_name);
            }

            let assigned_names: Vec<Option<&str>> = sequence
                .iter()
                .map(|original_name| table.alias(original_name))
                .collect();

            json!({ "obfuscation": obfuscation, "names": assigned_names })
        })
        .collect();

    insta::assert_yaml_snapshot!(given);
}
