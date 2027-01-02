use greybel_core::Position;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Analyzer, Dialect};

use crate::support::type_definition::type_definitions;
use crate::support::uri;
use crate::support::workspace::load;

#[test]
fn should_go_to_the_type_tag_of_a_custom_type() {
    let source = "// @type Point\n// @property {number} x\n\n// @param {Point} p\nf = function(p)\n  print p\nend function";

    assert_eq!(
        type_definitions(source, Position::new(6, 9)),
        [(1, 1, 1, 15)]
    );
}

#[test]
fn should_go_to_the_map_literal_that_made_a_map() {
    let source = "m = {\"a\": 1}\nprint m";

    assert_eq!(
        type_definitions(source, Position::new(2, 7)),
        [(1, 5, 1, 13)]
    );
}

#[test]
fn should_go_from_an_instance_to_its_class() {
    let source = "Dog = {\"name\": \"\"}\nd = new Dog\nprint d";

    assert_eq!(
        type_definitions(source, Position::new(3, 7)),
        [(1, 7, 1, 19)]
    );
}

#[test]
fn should_go_nowhere_for_api_and_primitive_types() {
    let source = "s = get_shell\nn = 1\nprint s\nprint n";

    assert_eq!(type_definitions(source, Position::new(3, 7)), []);
    assert_eq!(type_definitions(source, Position::new(4, 7)), []);
}

#[test]
fn should_find_type_definition_of_a_parameter_typed_by_an_importer() {
    let provider = MemoryProvider::from_iter([
        (
            "/util.src",
            "// @param {MyClass} item\nprocess = function(item)\n  return item\nend function\n",
        ),
        (
            "/main.src",
            "// @type MyClass\n// @property {number} x\n\n#include \"util.src\"\n",
        ),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &["/main.src"]);
    let locations: Vec<(String, u32)> = Analyzer::new(&workspace)
        .type_definition(&uri("/util.src"), Position::new(3, 10))
        .into_iter()
        .map(|location| (location.uri.path().to_owned(), location.range.start.line))
        .collect();

    assert_eq!(locations, [("/main.src".to_owned(), 1)]);
}

#[test]
fn should_find_type_definition_of_a_member_that_only_an_importer_sets() {
    let provider = MemoryProvider::from_iter([
        (
            "/app.src",
            "Service = {}\nService.child = {\"x\": 1}\nApp = {}\n",
        ),
        (
            "/util.src",
            "#include \"app.src\"\nprint App.service.child\n",
        ),
        (
            "/main.src",
            "#include \"app.src\"\nApp.service = Service\n#include \"util.src\"\n",
        ),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &["/main.src"]);

    for (column, line) in [(11, 1), (20, 2)] {
        let locations: Vec<(String, u32)> = Analyzer::new(&workspace)
            .type_definition(&uri("/util.src"), Position::new(2, column))
            .into_iter()
            .map(|location| (location.uri.path().to_owned(), location.range.start.line))
            .collect();

        assert_eq!(
            locations,
            [("/app.src".to_owned(), line)],
            "column {column}"
        );
    }
}
