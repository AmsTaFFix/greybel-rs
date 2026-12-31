use greybel_core::highlight::Highlighter;
use greybel_core::{Dialect, ErrorCode, MAX_NODE_DEPTH, Parser};
use greybel_test_support::definition::node_depth::{
    CHAIN_LENGTH, assert_no_failures, create_nested_programs, create_operator_chains,
    create_programs_at_max_depth,
};

use crate::support::create_greybel_options;

#[test]
fn should_parse_code_at_the_nesting_limit() {
    let cases = create_programs_at_max_depth();

    let outcomes: Vec<_> = cases
        .iter()
        .map(|(shape, source)| (shape, Parser::new(source, create_greybel_options()).parse()))
        .collect();

    assert_no_failures(outcomes);
}

#[test]
fn should_reject_code_nested_past_the_depth_limit() {
    let cases: Vec<_> = [MAX_NODE_DEPTH + 8, 100_000]
        .into_iter()
        .flat_map(create_nested_programs)
        .collect();

    let outcomes: Vec<_> = cases
        .iter()
        .map(|(shape, source)| {
            (
                *shape,
                Parser::new(source, create_greybel_options()).parse(),
            )
        })
        .collect();

    for (shape, result) in outcomes {
        let error = result.expect_err(shape);

        assert_eq!(error.code(), ErrorCode::NodeDepthLimit, "{shape}: {error}");
    }
}

#[test]
fn should_skip_a_statement_past_the_depth_limit_in_an_unsafe_parse() {
    let cases: Vec<_> = create_nested_programs(100_000)
        .into_iter()
        .map(|(shape, source)| (shape, format!("{source}\ny = 2\n")))
        .collect();

    let outcomes: Vec<_> = cases
        .iter()
        .map(|(shape, source)| {
            (
                shape,
                Parser::new(source, create_greybel_options()).parse_unsafe(),
            )
        })
        .collect();

    for (shape, output) in outcomes {
        assert!(
            output
                .errors
                .iter()
                .any(|error| error.code() == ErrorCode::NodeDepthLimit),
            "{shape}"
        );

        let last_statement = output.ast.body().last().copied().expect("statements");

        assert_eq!(output.ast.text(last_statement), Some("y = 2"), "{shape}");
    }
}

#[test]
fn should_parse_operator_chains_of_any_length() {
    let cases = create_operator_chains(CHAIN_LENGTH);

    let outcomes: Vec<_> = cases
        .iter()
        .map(|(shape, source)| {
            let parse_result = Parser::new(source, create_greybel_options()).parse();

            if let Ok(ast) = &parse_result {
                assert!(
                    !Highlighter::new(ast).tokens(Dialect::Greybel).is_empty(),
                    "{shape}"
                );
            }

            (shape, parse_result)
        })
        .collect();

    assert_no_failures(outcomes);
}

#[test]
fn should_walk_an_operator_chain_from_its_first_operand() {
    let ast = Parser::new("x = 1 + 2 * 3 - 4", create_greybel_options())
        .parse()
        .unwrap();
    let value = ast
        .nodes()
        .children(ast.body()[0])
        .last()
        .copied()
        .expect("the assignment's value");

    let chain = ast.operator_chain(value);

    assert_eq!(ast.text(chain.first), Some("1"));
    assert_eq!(
        chain
            .links
            .iter()
            .map(|&link| ast.text(link))
            .collect::<Vec<_>>(),
        [Some("1 + 2 * 3"), Some("1 + 2 * 3 - 4")]
    );
}
