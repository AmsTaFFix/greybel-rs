use crate::support::overrides::{
    CLASS_CHAIN_FILES, EXTENDS_COMMON_NAME_FILES, EXTENDS_NEW_ONLY_FILES,
    EXTENDS_TYPE_STATEMENT_FILES, OverrideProject, TYPE_CHAIN_FILES,
};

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

#[test]
fn should_find_a_direct_class_subtype_of_a_common_parent_name_across_imports() {
    let project = OverrideProject::load_files(&EXTENDS_COMMON_NAME_FILES);
    let [ctx] = project
        .prepare_type_hierarchy(0)
        .try_into()
        .expect("one item");
    let [command_ctx] = project
        .prepare_type_hierarchy(1)
        .try_into()
        .expect("one item");

    // Only `CommandCtx` is a direct subtype of `Ctx`; `DeepCtx` is one of `CommandCtx`, not of `Ctx` itself, even
    // though `Ctx` is a common word and a file that only prints it (`noise_ctx.src`) is in the same programs.
    assert_eq!(project.subtypes(&ctx), [("CommandCtx".to_owned(), (2, 14))]);
    assert_eq!(
        project.subtypes(&command_ctx),
        [("DeepCtx".to_owned(), (2, 7))]
    );
}

#[test]
fn should_find_a_direct_type_statement_subtype_of_a_declared_type() {
    let project = OverrideProject::load_files(&EXTENDS_TYPE_STATEMENT_FILES);
    let [shape] = project
        .prepare_type_hierarchy(0)
        .try_into()
        .expect("one item");
    let [square] = project
        .prepare_type_hierarchy(1)
        .try_into()
        .expect("one item");

    // `BigSquare extends Square` is a direct subtype of `Square`, not of `Shape`.
    assert_eq!(project.subtypes(&shape), [("Square".to_owned(), (2, 6))]);
    assert_eq!(
        project.subtypes(&square),
        [("BigSquare".to_owned(), (5, 6))]
    );
}

#[test]
fn should_give_no_subtype_for_an_instance_created_with_new_alone() {
    let project = OverrideProject::load_files(&EXTENDS_NEW_ONLY_FILES);
    let [base] = project
        .prepare_type_hierarchy(0)
        .try_into()
        .expect("one item");

    // `new Base` alone, with no `@extends`, `extends` statement or class extends anywhere, names no subtype: the
    // instance it creates has no declared name of its own to list.
    assert_eq!(project.subtypes(&base), []);
}
