use greybel_core::{ParseOutput, Parser};

use crate::support::create_greybel_options;
use crate::support::scopes::{collect_function_scopes, collect_names};

#[test]
fn should_record_the_definitions_of_a_function_and_its_outer_scope() {
    let source = "f = function(a)\n  b = 1\n  return b\nend function\nc = 2\n";

    let ast = Parser::new(source, create_greybel_options())
        .parse()
        .unwrap();

    let [function] = collect_function_scopes(&ast)[..] else {
        panic!("one function scope");
    };

    assert_eq!(
        collect_names(&ast, ast.list(function.definitions)),
        ["a", "b"]
    );
    assert_eq!(ast.list(function.return_statements).len(), 1);
    assert_eq!(
        collect_names(&ast, ast.list(ast.scope().definitions)),
        ["f", "c"]
    );
}

#[test]
fn should_keep_a_closed_function_scope_when_its_end_statement_is_undone() {
    let source = "f = function\n  a = 1\nend function )\n  b = 2\nend function\n";

    let output = ParseOutput::parse_unsafe(source, create_greybel_options());

    assert!(output.all_errors().next().is_some());

    let [function] = collect_function_scopes(&output.ast)[..] else {
        panic!("one function scope");
    };

    assert_eq!(
        collect_names(&output.ast, output.ast.list(function.definitions)),
        ["a", "b"]
    );
    assert_eq!(
        collect_names(&output.ast, output.ast.list(output.ast.scope().definitions)),
        ["f"]
    );
}

#[test]
fn should_drop_the_scope_of_a_function_opened_by_an_undone_statement() {
    let source = "f = function )\nx = 1\n";

    let output = ParseOutput::parse_unsafe(source, create_greybel_options());

    assert!(output.all_errors().next().is_some());
    assert!(collect_function_scopes(&output.ast).is_empty());
    assert_eq!(
        collect_names(&output.ast, output.ast.list(output.ast.scope().definitions)),
        ["x"]
    );
}
