use crate::support::overrides::{CLASS_CHAIN_FILES, OverrideProject, TYPE_CHAIN_FILES};

#[test]
fn should_prepare_a_class_and_its_supertype_and_subtype() {
    let project = OverrideProject::load_files(&CLASS_CHAIN_FILES);
    let [item] = project
        .prepare_type_hierarchy(2)
        .try_into()
        .expect("one item");

    assert_eq!(item.name, "Dog");
    assert_eq!(project.supertypes(&item), [("Animal".to_owned(), (1, 14))]);
    assert_eq!(project.subtypes(&item), [("Puppy".to_owned(), (3, 7))]);
}

#[test]
fn should_give_no_supertype_for_a_root_class() {
    let project = OverrideProject::load_files(&CLASS_CHAIN_FILES);
    let [item] = project
        .prepare_type_hierarchy(0)
        .try_into()
        .expect("one item");

    assert_eq!(item.name, "Animal");
    assert_eq!(project.supertypes(&item), []);
    assert_eq!(project.subtypes(&item), [("Dog".to_owned(), (2, 14))]);
}

#[test]
fn should_give_no_subtype_for_a_leaf_class() {
    let project = OverrideProject::load_files(&CLASS_CHAIN_FILES);
    let [item] = project
        .prepare_type_hierarchy(5)
        .try_into()
        .expect("one item");

    assert_eq!(item.name, "Puppy");
    assert_eq!(project.subtypes(&item), []);
}

#[test]
fn should_prepare_the_same_class_at_a_use_of_its_name_as_at_its_declaration() {
    let project = OverrideProject::load_files(&CLASS_CHAIN_FILES);

    assert_eq!(
        project.prepare_type_hierarchy(3),
        project.prepare_type_hierarchy(0)
    );
}

#[test]
fn should_give_no_items_where_no_class_or_type_is_named() {
    let project = OverrideProject::load_files(&CLASS_CHAIN_FILES);

    assert_eq!(project.prepare_type_hierarchy(6), []);
}

#[test]
fn should_prepare_a_declared_type_and_its_supertype_and_subtype() {
    let project = OverrideProject::load_files(&TYPE_CHAIN_FILES);
    let [shape] = project
        .prepare_type_hierarchy(0)
        .try_into()
        .expect("one item");
    let [square] = project
        .prepare_type_hierarchy(1)
        .try_into()
        .expect("one item");

    assert_eq!(shape.name, "Shape");
    assert_eq!(square.name, "Square");
    assert_eq!(project.subtypes(&shape), [("Square".to_owned(), (2, 11))]);
    assert_eq!(project.supertypes(&square), [("Shape".to_owned(), (1, 11))]);
    assert_eq!(project.supertypes(&shape), []);
    assert_eq!(project.subtypes(&square), []);
}

#[test]
fn should_prepare_the_same_declared_type_at_a_use_of_its_name_as_at_its_declaration() {
    let project = OverrideProject::load_files(&TYPE_CHAIN_FILES);

    assert_eq!(
        project.prepare_type_hierarchy(2),
        project.prepare_type_hierarchy(0)
    );
}
