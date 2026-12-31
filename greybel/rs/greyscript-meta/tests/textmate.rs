use greybel_test_support::definition::textmate::assert_grammar_api;

#[test]
fn should_highlight_the_api_in_the_textmate_grammar() {
    assert_grammar_api(
        greyscript_meta::container(),
        "greyscript-meta",
        "greyscript-textmate",
        "greyscript.tmLanguage.json",
    );
}
