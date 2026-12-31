use greybel_test_support::definition::meta::create_snapshot_parts;

#[test]
fn should_dump_the_container() {
    let parts = create_snapshot_parts(miniscript_meta::container());

    for (name, part) in parts {
        insta::assert_yaml_snapshot!(name, part);
    }
}
