use greybel_core::Position;
use greybel_type_analyzer::{Analyzer, Dialect};

use crate::support::call_hierarchy::{
    incoming_calls, list_callers_in, outgoing_calls, prepared_items, summary,
};
use crate::support::documents::{with_exported_module, with_shared_library, with_shared_members};
use crate::support::{PATH, uri, with_document};

#[test]
fn should_prepare_the_function_at_its_name_or_a_reference() {
    assert_eq!(
        prepared_items(Position::new(1, 3)),
        [("helper".to_owned(), (1, 1))]
    );
    assert_eq!(
        prepared_items(Position::new(10, 2)),
        [("run".to_owned(), (4, 1))]
    );
    assert_eq!(prepared_items(Position::new(5, 4)), []);
}

#[test]
fn should_list_the_callers_of_a_function() {
    assert_eq!(
        incoming_calls(Position::new(1, 3)),
        [
            ("run".to_owned(), vec![(5, 7), (6, 7)]),
            ("/main.src".to_owned(), vec![(11, 1)]),
        ]
    );
}

#[test]
fn should_list_the_callers_of_a_function_stored_in_a_map() {
    let source = "App = {}
App.format = function(x)
  return x
end function
run = function()
  return App.format(1)
end function
App.format(2)";

    assert_eq!(
        list_callers_in(source, Position::new(2, 6)),
        [
            ("run".to_owned(), vec![(6, 14)]),
            ("/main.src".to_owned(), vec![(8, 5)]),
        ]
    );
}

#[test]
fn should_list_the_functions_a_function_calls() {
    assert_eq!(
        outgoing_calls(Position::new(4, 2)),
        [("helper".to_owned(), vec![(5, 7), (6, 7)])]
    );
}

#[test]
fn should_list_the_callers_of_an_exported_function_in_importing_files() {
    let workspace = with_exported_module();

    let callers =
        summary(Analyzer::new(&workspace).incoming_calls(&uri("/game.src"), Position::new(1, 8)));

    assert_eq!(
        callers,
        [
            ("handle_input".to_owned(), vec![(5, 3)]),
            ("update".to_owned(), vec![(3, 8)]),
            ("/main.src".to_owned(), vec![(5, 6)]),
        ]
    );
}

#[test]
fn should_drop_a_members_declaration_and_export_entry_but_keep_a_handoff() {
    let source = "App = {}
App.format = function(x)
  return x
end function
run = function()
  return App.format(1)
end function
hand_off = @App.format
module.exports = { \"format\": @App.format }
App.format(2)";

    assert_eq!(
        list_callers_in(source, Position::new(2, 6)),
        [
            ("run".to_owned(), vec![(6, 14)]),
            ("/main.src".to_owned(), vec![(8, 17), (10, 5)]),
        ],
        "the declaration and the module.exports entry are dropped; the plain handoff is kept"
    );
}

#[test]
fn should_list_the_callers_of_every_program_that_imports_the_function() {
    let workspace = with_shared_library();

    let callers =
        summary(Analyzer::new(&workspace).incoming_calls(&uri("/lib.src"), Position::new(1, 8)));

    assert_eq!(
        callers,
        [
            ("run".to_owned(), vec![(3, 7)]),
            ("/tool.src".to_owned(), vec![(2, 5)]),
        ]
    );
}

#[test]
fn should_list_the_callers_of_a_prepared_member_and_not_those_of_its_map() {
    let workspace = with_shared_members();
    let analyzer = Analyzer::new(&workspace);

    for character in [1, 6] {
        let items = analyzer.prepare_call_hierarchy(&uri("/app.src"), Position::new(2, character));

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "App.format");
        assert_eq!(items[0].selection_range.start, Position::new(2, 5));
        assert_eq!(
            summary(analyzer.incoming_calls(&items[0].uri, items[0].selection_range.start)),
            [
                ("run".to_owned(), vec![(4, 7), (5, 14)]),
                ("/tool.src".to_owned(), vec![(3, 16)]),
            ]
        );
    }

    assert_eq!(
        summary(analyzer.incoming_calls(&uri("/app.src"), Position::new(2, 1))),
        [
            ("run".to_owned(), vec![(4, 7), (5, 14)]),
            ("/tool.src".to_owned(), vec![(3, 16)]),
        ],
        "the map's name in the declaration stands for the declared member"
    );
}

#[test]
fn should_not_list_other_uses_of_a_members_name_as_calls() {
    let source = "App = {}
App.format = function(x = 1)
  return x
end function
run = function()
  if not App.hasIndex(\"format\") then App.format = @run
  return App[\"format\"]
end function
table = {\"run\": App.format}";

    assert_eq!(
        list_callers_in(source, Position::new(2, 6)),
        [
            ("run".to_owned(), vec![(7, 15)]),
            ("/main.src".to_owned(), vec![(9, 21)]),
        ]
    );
}

#[test]
fn should_prepare_the_member_at_each_of_its_definitions() {
    let source = "App = {}
App.format = function(x)
  return x
end function
App.format = function(x)
  return x + 1
end function
App.format(1)";
    let workspace = with_document(Dialect::Greybel, source);
    let lines: Vec<u32> = Analyzer::new(&workspace)
        .prepare_call_hierarchy(&uri(PATH), Position::new(2, 6))
        .iter()
        .map(|item| item.selection_range.start.line)
        .collect();

    assert_eq!(lines, [2]);
}

#[test]
fn should_list_the_calls_of_a_generated_create() {
    let source = "class Animal
  constructor()
  end function
end class
run = function()
  return Animal.create
end function
Animal.create";

    assert_eq!(
        list_callers_in(source, Position::new(6, 17)),
        [
            ("run".to_owned(), vec![(6, 17)]),
            ("/main.src".to_owned(), vec![(8, 8)]),
        ]
    );
}

#[test]
fn should_follow_a_function_without_a_name_from_its_item() {
    let source = "helper = function(x)
  return x
end function
create = function()
  return function()
    return helper(1)
  end function
end function";
    let workspace = with_document(Dialect::Greybel, source);
    let analyzer = Analyzer::new(&workspace);
    let callers = analyzer.incoming_calls(&uri(PATH), Position::new(1, 3));
    let item = &callers[0].item;
    let start = item.selection_range.start;

    assert_eq!(item.name, "function");
    assert_eq!(summary(analyzer.incoming_calls(&item.uri, start)), []);
    assert_eq!(
        summary(analyzer.outgoing_calls(&item.uri, start)),
        [("helper".to_owned(), vec![(6, 12)])]
    );
}
