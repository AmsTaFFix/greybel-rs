//! Only the `general-functions` and `type-methods` match patterns are generated.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use meta_utils::Container;
use serde_json::Value;

use super::output_folder::OutputFolder;

const GENERAL: &str = "general";

pub fn assert_grammar_api(
    container: &Container,
    package: &'static str,
    textmate: &str,
    file: &str,
) {
    let folder = Path::new(env!("GREYBEL_TS")).join(textmate).join("src");
    let grammar = fs::read_to_string(folder.join(file)).expect("the grammar reads");

    OutputFolder::create_typescript(folder, package)
        .assert_up_to_date(file, inject_api_into_grammar(&grammar, container));
}

fn inject_api_into_grammar(grammar: &str, container: &Container) -> String {
    let mut general = BTreeSet::new();
    let mut methods = BTreeSet::new();

    for signature in container.signatures() {
        let names = if signature.type_name() == GENERAL {
            &mut general
        } else {
            &mut methods
        };

        names.extend(
            signature
                .public_definitions()
                .filter(|(_, definition)| definition.as_function().is_some())
                .map(|(name, _)| name.as_str()),
        );
    }

    let grammar = replace_match(
        grammar,
        "general-functions",
        &format_alternation(r"\b", &general),
    );

    replace_match(
        &grammar,
        "type-methods",
        &format_alternation(r"\.", &methods),
    )
}

fn format_alternation(prefix: &str, names: &BTreeSet<&str>) -> String {
    format!(
        r"{prefix}({})\b",
        names.iter().copied().collect::<Vec<_>>().join("|")
    )
}

fn replace_match(grammar: &str, rule: &str, pattern: &str) -> String {
    let json: Value = serde_json::from_str(grammar).expect("the grammar is JSON");
    let current = json["repository"][rule]["match"]
        .as_str()
        .unwrap_or_else(|| panic!("the grammar's rule {rule} has a match"));
    let quote = |text: &str| serde_json::to_string(text).expect("a string serializes");
    let (current, replacement) = (quote(current), quote(pattern));

    assert_eq!(
        grammar.matches(&current).count(),
        1,
        "the match of {rule} is written once"
    );

    grammar.replacen(&current, &replacement, 1)
}
