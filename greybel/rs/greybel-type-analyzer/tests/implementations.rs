use crate::support::overrides::{
    CLASS_CHAIN_FILES, DECLARED_MEMBER_CHAIN_FILES, OverrideProject, TYPE_CHAIN_FILES,
};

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

#[test]
fn should_list_every_descendant_that_implements_a_declared_member_also_indirectly() {
    let project = OverrideProject::load_files(&DECLARED_MEMBER_CHAIN_FILES);

    // Square (a direct child of Shape) and BigSquare (a child of Square, so an indirect
    // descendant of Shape) each give their own `area`; Circle, which extends Shape and
    // implements nothing, is not among them.
    assert_eq!(project.implementations(0), [(5, 8), (12, 11)]);

    // Asked at Square's own `area`, only its strict descendant BigSquare's is an override.
    assert_eq!(project.implementations(1), [(12, 11)]);

    // BigSquare has no descendant of its own.
    assert_eq!(project.implementations(2), []);
}

#[test]
fn should_give_the_same_implementors_at_a_use_through_a_parameter_of_the_declared_type() {
    let project = OverrideProject::load_files(&DECLARED_MEMBER_CHAIN_FILES);

    assert_eq!(project.implementations(3), project.implementations(0));
}
