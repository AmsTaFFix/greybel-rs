use crate::support::overrides::{CLASS_CHAIN_FILES, OverrideProject, TYPE_CHAIN_FILES};

#[test]
fn should_list_every_class_that_extends_a_class_indirectly() {
    let project = OverrideProject::load_files(&CLASS_CHAIN_FILES);

    assert_eq!(project.implementations(0), [(2, 14), (3, 7)]);
}

#[test]
fn should_give_the_same_classes_at_a_use_of_the_name_as_at_its_declaration() {
    let project = OverrideProject::load_files(&CLASS_CHAIN_FILES);

    assert_eq!(project.implementations(3), project.implementations(0));
}

#[test]
fn should_list_only_the_override_of_a_method_not_a_non_overriding_descendant() {
    let project = OverrideProject::load_files(&CLASS_CHAIN_FILES);

    assert_eq!(project.implementations(1), [(3, 3)]);
}

#[test]
fn should_answer_empty_past_the_last_override_in_a_chain() {
    let project = OverrideProject::load_files(&CLASS_CHAIN_FILES);

    assert_eq!(project.implementations(6), []);
}

#[test]
fn should_list_every_declared_type_that_extends_a_declared_type() {
    let project = OverrideProject::load_files(&TYPE_CHAIN_FILES);

    assert_eq!(project.implementations(0), [(2, 11)]);
}

#[test]
fn should_give_the_same_declared_type_at_a_use_of_its_name_as_at_its_declaration() {
    let project = OverrideProject::load_files(&TYPE_CHAIN_FILES);

    assert_eq!(project.implementations(2), project.implementations(0));
}

#[test]
fn should_answer_empty_for_a_declared_type_with_nothing_extending_it() {
    let project = OverrideProject::load_files(&TYPE_CHAIN_FILES);

    assert_eq!(project.implementations(1), []);
}
