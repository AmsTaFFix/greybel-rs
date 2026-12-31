use crate::{Dialect, ParseOutput, ParserOptions};

#[test]
fn should_keep_no_capacity_beyond_the_parsed_tree() {
    let source = format!("art = \"{}\"\nprint(art)", "x".repeat(100_000));
    let ast = ParseOutput::parse_unsafe(&source, ParserOptions::new(Dialect::GreyScript)).ast;

    assert_eq!(ast.nodes().excess_capacity(), 0);
}
