use greybel_core::Position;
use greybel_type_analyzer::{Analyzer, InlayHintKind, InlayHintOptions};

use crate::support::programs::{
    LIBRARY, NESTED_MAIN, NESTED_TABLE, OUTER_MAIN, OUTER_TABLE, create_nested_projects,
    create_two_programs, library_range,
};
use crate::support::uri;
use crate::support::workspace::{reference_places, renamed_files};

#[test]
fn should_show_the_type_of_each_program_in_a_hover_when_the_types_differ() {
    let workspace = create_two_programs();

    let hover = Analyzer::new(&workspace)
        .hover(&uri(LIBRARY), Position::new(1, 2))
        .expect("a hover over copy");

    assert_eq!(
        hover.text,
        "copy: number (when run from /app/number.src)\ncopy: string (when run from /app/text.src)"
    );
}

#[test]
fn should_show_one_type_in_a_hover_when_the_programs_agree() {
    let workspace = create_two_programs();

    let hover = Analyzer::new(&workspace)
        .hover(&uri(LIBRARY), Position::new(2, 2))
        .expect("a hover over fixed");

    assert_eq!(hover.text, "fixed: number");
}

#[test]
fn should_complete_the_names_of_every_program() {
    let workspace = create_two_programs();

    let labels: Vec<String> = Analyzer::new(&workspace)
        .completions(&uri(LIBRARY), Position::new(4, 15))
        .into_iter()
        .map(|item| item.label)
        .collect();

    assert!(labels.contains(&"only_number".to_owned()), "{labels:?}");
    assert!(labels.contains(&"only_text".to_owned()), "{labels:?}");
    assert_eq!(
        labels.iter().filter(|label| *label == "value").count(),
        1,
        "a name of both programs appears once"
    );
}

#[test]
fn should_show_the_signature_of_each_program() {
    let workspace = create_two_programs();

    let labels: Vec<String> = Analyzer::new(&workspace)
        .signature_help(&uri(LIBRARY), Position::new(3, 6))
        .into_iter()
        .map(|signature| signature.label)
        .collect();

    assert_eq!(labels.len(), 2, "{labels:?}");
    assert!(labels[0].starts_with("pick(count"), "{labels:?}");
    assert!(labels[1].starts_with("pick(name"), "{labels:?}");
}

#[test]
fn should_hint_the_union_of_the_types_of_the_programs() {
    let workspace = create_two_programs();

    let hints: Vec<String> = Analyzer::new(&workspace)
        .inlay_hints(&uri(LIBRARY), library_range(), InlayHintOptions::default())
        .into_iter()
        .filter(|hint| hint.kind == InlayHintKind::Type && hint.position.line == 1)
        .map(|hint| hint.label)
        .collect();

    assert_eq!(hints, [": number or string"]);
}

#[test]
fn should_prepare_the_call_hierarchy_of_the_function_of_each_program() {
    let workspace = create_two_programs();

    let files: Vec<String> = Analyzer::new(&workspace)
        .prepare_call_hierarchy(&uri(LIBRARY), Position::new(3, 2))
        .into_iter()
        .map(|item| item.uri.to_string())
        .collect();

    assert_eq!(files.len(), 2, "{files:?}");
    assert!(
        files.iter().any(|file| file.ends_with("number.src")),
        "{files:?}"
    );
    assert!(
        files.iter().any(|file| file.ends_with("text.src")),
        "{files:?}"
    );
}

#[test]
fn should_suggest_a_name_that_only_a_later_program_has() {
    let workspace = create_two_programs();
    let range = library_range();

    let titles: Vec<String> = Analyzer::new(&workspace)
        .code_actions(&uri(LIBRARY), range)
        .into_iter()
        .map(|action| action.title)
        .collect();

    assert!(
        titles.contains(&"Change to \"only_text\"".to_owned()),
        "{titles:?}"
    );
}

#[test]
fn should_find_the_references_of_a_global_only_in_the_programs_that_load_it() {
    let workspace = create_nested_projects(
        "import_code(\"/src/lib/table.src\")\nprint(\"outer: \" + TABLE.name)\n",
    );
    let start = Position::new(1, 1);

    assert_eq!(
        reference_places(&workspace, OUTER_TABLE, start),
        [
            (OUTER_TABLE.to_owned(), start),
            (OUTER_MAIN.to_owned(), Position::new(2, 19)),
        ]
    );
    assert_eq!(
        reference_places(&workspace, NESTED_MAIN, Position::new(2, 19)),
        [
            (NESTED_TABLE.to_owned(), start),
            (NESTED_MAIN.to_owned(), Position::new(2, 19)),
        ]
    );
    assert_eq!(
        renamed_files(&workspace, OUTER_TABLE, start, "ROWS"),
        [OUTER_TABLE, OUTER_MAIN]
    );
}

#[test]
fn should_find_the_references_of_a_global_in_a_program_that_loads_it_from_another_folder() {
    let workspace = create_nested_projects(
        "import_code(\"/tools/other/src/lib/table.src\")\nprint(TABLE.name)\n",
    );

    assert_eq!(
        reference_places(&workspace, OUTER_MAIN, Position::new(2, 7)),
        [
            (OUTER_MAIN.to_owned(), Position::new(2, 7)),
            (NESTED_TABLE.to_owned(), Position::new(1, 1)),
            (NESTED_MAIN.to_owned(), Position::new(2, 19)),
        ]
    );
    assert!(
        reference_places(&workspace, OUTER_TABLE, Position::new(1, 1))
            .iter()
            .all(|(path, _)| path == OUTER_TABLE)
    );
}
