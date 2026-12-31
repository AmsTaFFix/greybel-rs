use greybel_test_support::definition::meta::{assert_no_errors, find_consistency_errors};

#[test]
fn should_bundle_consistent_data() {
    let container = miniscript_meta::container();

    let errors = find_consistency_errors(container);

    assert_no_errors(&errors);
}
