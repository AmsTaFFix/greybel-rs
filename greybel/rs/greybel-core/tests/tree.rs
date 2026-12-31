use greybel_core::NodeKind;

use crate::support::tree::collect_path_names;

#[test]
fn should_descend_to_the_deepest_node_at_an_offset() {
    let source = "x = foo.bar(1, \"a\")\nif x then\n  y = [x]\nend if";
    let ast = greybel_core::Ast::parse(source, greybel_core::ParserOptions::default()).unwrap();
    let find_offset = |text: &str| source.find(text).unwrap();
    let offsets = [
        find_offset("bar"),
        find_offset("bar") + 3,
        find_offset("(1") + 1,
        find_offset("1"),
        find_offset("[x]") + 1,
        source.len() + 10,
    ];

    let [bar, after_bar, argument, first_number, list_value, past_end] =
        offsets.map(|offset| collect_path_names(&ast, offset));

    assert_eq!(
        bar,
        [
            "Chunk",
            "AssignmentStatement",
            "CallExpression",
            "MemberExpression",
            "Identifier"
        ]
    );
    assert_eq!(
        after_bar,
        [
            "Chunk",
            "AssignmentStatement",
            "CallExpression",
            "MemberExpression",
            "Identifier"
        ]
    );
    assert_eq!(
        argument,
        [
            "Chunk",
            "AssignmentStatement",
            "CallExpression",
            "NumericLiteral"
        ]
    );
    assert_eq!(
        first_number,
        [
            "Chunk",
            "AssignmentStatement",
            "CallExpression",
            "NumericLiteral"
        ]
    );
    assert_eq!(
        list_value,
        [
            "Chunk",
            "IfStatement",
            "IfClause",
            "AssignmentStatement",
            "ListConstructorExpression",
            "ListValue",
            "Identifier"
        ]
    );
    assert_eq!(past_end, ["Chunk"]);
}

#[test]
fn should_take_literal_text_from_the_source_under_its_span() {
    let ast = greybel_core::Ast::parse(
        "x = [\"a\"\"b\", 1.50, -2, true, null]",
        greybel_core::ParserOptions::default(),
    )
    .unwrap();

    let texts: Vec<&str> = ast
        .literals
        .iter()
        .map(|&id| ast.text(id).unwrap())
        .collect();

    for &id in &ast.literals {
        assert!(matches!(ast.kind(id), NodeKind::Literal(_)));
    }

    assert_eq!(texts, ["\"a\"\"b\"", "1.50", "2", "true", "null"]);
}
