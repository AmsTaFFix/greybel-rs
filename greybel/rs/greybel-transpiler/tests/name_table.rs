use greybel_transpiler::names::*;

use crate::support::name_table::{create_alias, create_table};

#[test]
fn should_count_names_up_over_the_charset() {
    let mut table = NameTable::new(vec!['A', 'B']);
    let original_names = ["a", "b", "c", "d", "e", "f", "g"];
    let created_names: Vec<_> = original_names
        .iter()
        .map(|name| create_alias(&mut table, name))
        .collect();

    assert_eq!(created_names, ["A", "BA", "AB", "BBA", "AAB", "ABA", "ABB"]);
}

#[test]
fn should_give_a_created_name_again() {
    let mut table = create_table(&['A', 'B'], &[], &["a", "b", "c", "d", "e", "f", "g"]);
    let name = table.create("c");

    assert_eq!(name, Some("AB"));
}

#[test]
fn should_not_name_a_forbidden_original() {
    let mut table = create_table(&['A', 'B', 'C'], &["B"], &[]);
    let name = table.create("B");

    assert_eq!(name, None);
}

#[test]
fn should_skip_forbidden_names() {
    let mut table = create_table(&['A', 'B', 'C'], &["B"], &["B"]);
    let name = table.create("x");

    assert_eq!(name, Some("A"));
}

#[test]
fn should_skip_a_name_equal_to_the_original() {
    let mut table = create_table(&['A', 'B', 'C'], &["B"], &["B", "x"]);
    let name = table.create("C");

    assert_eq!(name, Some("CA"));
}

#[test]
fn should_not_get_a_name_for_a_forbidden_original() {
    let table = create_table(&['A', 'B', 'C'], &["B"], &["B", "x", "C"]);
    let name = table.alias("B");

    assert_eq!(name, None);
}

#[test]
fn should_give_the_first_name_to_the_first_original() {
    let mut table = create_table(&['A', 'B', 'C', 'D'], &[], &[]);
    let name = table.create("foo");

    assert_eq!(name, Some("A"));
}

#[test]
fn should_name_an_original_equal_to_a_given_name() {
    let mut table = create_table(&['A', 'B', 'C', 'D'], &[], &["foo"]);
    let name = table.create("A");

    assert_eq!(name, Some("B"));
}

#[test]
fn should_rename_the_earlier_original_on_a_clash() {
    let table = create_table(&['A', 'B', 'C', 'D'], &[], &["foo", "A"]);
    let name = table.alias("foo");

    assert_eq!(name, Some("C"));
}
