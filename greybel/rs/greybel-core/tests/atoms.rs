use greybel_core::ast::*;

use crate::support::atoms::create_sample_atoms;

#[test]
fn should_return_the_same_atom_for_equal_text() {
    let (mut atoms, foo, _) = create_sample_atoms();

    let repeated_atom = atoms.insert("foo");

    assert_eq!(repeated_atom, foo);
}

#[test]
fn should_return_another_atom_for_other_text() {
    let mut atoms = AtomTable::default();
    let foo = atoms.insert("foo");

    let bar = atoms.insert("bar");

    assert_ne!(foo, bar);
}

#[test]
fn should_resolve_an_atom_to_its_text() {
    let (atoms, foo, bar) = create_sample_atoms();

    let [foo_text, bar_text] = [foo, bar].map(|atom| atoms.resolve(atom));

    assert_eq!(foo_text, "foo");
    assert_eq!(bar_text, "bar");
}

#[test]
fn should_get_the_atom_of_inserted_text_only() {
    let (atoms, _, bar) = create_sample_atoms();

    let [found_atom, missing_atom] = ["bar", "baz"].map(|text| atoms.get(text));

    assert_eq!(found_atom, Some(bar));
    assert_eq!(missing_atom, None);
}

#[test]
fn should_count_each_text_once() {
    let (atoms, _, _) = create_sample_atoms();

    let len = atoms.len();

    assert_eq!(len, 2);
}
