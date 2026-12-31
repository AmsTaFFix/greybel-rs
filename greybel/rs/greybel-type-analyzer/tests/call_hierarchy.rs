use greybel_core::Position;
use greybel_type_analyzer::Analyzer;

use crate::support::call_hierarchy::{
    incoming_calls, list_callers_in, outgoing_calls, prepared_items, summary,
};
use crate::support::documents::{with_exported_module, with_shared_library};
use crate::support::uri;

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
