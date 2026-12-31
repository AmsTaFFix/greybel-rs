use greybel_type_analyzer::{Analyzer, Dialect};

use super::{PATH, globals, locals, miniscript_globals, uri, with_document};

pub const ITEM: &str = "item = 1\nif rnd then item = \"hello\"\n";
pub const THREE: &str = "item = 1\nif rnd then item = \"hello\"\nif rnd then item = {}\n";
pub const NULLABLE: &str = "item = null\nif rnd then item = \"hello\"\n";
pub const SHELL: &str = "m = {\"shell\": null}\nif rnd then m.shell = \"s\"\n";

pub fn branches(prelude: &str, condition: &str) -> Vec<String> {
    miniscript_globals(
        &format!(
            "{prelude}if {condition} then\n  positive = item\nelse\n  negative = item\nend if"
        ),
        &["positive", "negative"],
    )
}

/// `{}` in `source` marks the branch statement.
pub fn compare_switch_and_if_branches(
    source: &str,
    subject: &str,
    target: &str,
    cases: &[&[&str]],
) -> (Vec<String>, Vec<String>) {
    let mut names: Vec<String> = (0..cases.len())
        .map(|index| format!("case{index}"))
        .collect();

    names.push("other".to_owned());

    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut switch = vec![format!("switch {subject}")];
    let mut chain = Vec::new();

    for (index, values) in cases.iter().enumerate() {
        let test = values
            .iter()
            .map(|value| format!("{subject} == {value}"))
            .collect::<Vec<_>>()
            .join(" or ");
        let keyword = if index == 0 { "if" } else { "else if" };
        let body = format!("globals.case{index} = {target}");

        switch.extend([format!("case {}", values.join(", ")), body.clone()]);
        chain.extend([format!("{keyword} {test} then"), body]);
    }

    let fallback = format!("globals.other = {target}");

    switch.extend(["else".to_owned(), fallback.clone(), "end switch".to_owned()]);
    chain.extend(["else".to_owned(), fallback, "end if".to_owned()]);

    let (switch, chain) = (switch.join("\n"), chain.join("\n"));

    (
        globals(Dialect::Greybel, &source.replace("{}", &switch), &names),
        globals(Dialect::Greybel, &source.replace("{}", &chain), &names),
    )
}

pub fn function_locals(source: &str, index: usize, names: &[&str]) -> Vec<String> {
    let workspace = with_document(Dialect::GreyScript, source);
    let analysis = Analyzer::new(&workspace)
        .analysis(&uri(PATH))
        .expect("the document is loaded");

    locals(analysis, index, names)
}
