use crate::support::overrides::{
    ANIMALS, CHAIN, MAP_ANIMALS, OverrideProject, SEPARATE_CLASSES, SIBLINGS, SUPER_CALL,
};

#[test]
fn should_find_a_method_and_its_override_from_each_definition_and_the_call() {
    let project = OverrideProject::load(ANIMALS);
    let locations = [(6, 2), (11, 38), (16, 2)];

    assert_eq!(project.references(0), locations);
    assert_eq!(project.references(1), locations);
    assert_eq!(project.references(2), locations);
}

#[test]
fn should_rename_an_override_with_the_method_it_overrides() {
    let project = OverrideProject::load(ANIMALS);
    let locations = [(6, 2), (11, 38), (16, 2)];

    assert_eq!(project.rename(2, "noise"), locations);
    assert_eq!(project.rename(0, "noise"), locations);
}

#[test]
fn should_rename_overrides_of_map_based_classes() {
    let project = OverrideProject::load(MAP_ANIMALS);
    let locations = [(2, 8), (6, 15), (9, 5)];

    assert_eq!(project.rename(1, "noise"), locations);
    assert_eq!(project.rename(0, "noise"), locations);
}

#[test]
fn should_rename_super_calls_with_the_override() {
    let project = OverrideProject::load(SUPER_CALL);
    let locations = [(2, 3), (7, 3), (8, 18), (11, 18)];

    assert_eq!(project.rename(1, "noise"), locations);
    assert_eq!(project.rename(0, "noise"), locations);
}

#[test]
fn should_rename_every_override_along_a_chain() {
    let project = OverrideProject::load(CHAIN);
    let locations = [(2, 3), (6, 17), (10, 3), (15, 3), (22, 3)];

    assert_eq!(project.rename(0, "title"), locations);
    assert_eq!(project.rename(1, "title"), locations);
}

#[test]
fn should_rename_sibling_overrides_through_their_base() {
    let project = OverrideProject::load(SIBLINGS);

    assert_eq!(
        project.rename(1, "noise"),
        [(2, 3), (6, 17), (10, 3), (15, 3), (20, 18)]
    );
}

#[test]
fn should_keep_same_named_methods_apart_without_a_shared_definition() {
    let project = OverrideProject::load(SEPARATE_CLASSES);
    let edits = project.rename(0, "noise");

    assert!(edits.contains(&(5, 3)));
    assert!(!edits.contains(&(11, 3)));
    assert!(!edits.contains(&(16, 3)));
}

#[test]
fn should_go_to_every_override_that_a_call_can_reach() {
    let project = OverrideProject::load(SIBLINGS);

    assert_eq!(project.definition(0), [(2, 3), (10, 3), (15, 3)]);
    assert_eq!(project.definition(1), [(10, 3)]);
    assert!(!project.definition(2).contains(&(15, 3)));
}

#[test]
fn should_prepare_every_override_that_a_call_can_reach() {
    let project = OverrideProject::load(SIBLINGS);
    let mut starts: Vec<(u32, u32)> = project
        .prepare_call_hierarchy(0)
        .iter()
        .map(|item| {
            (
                item.selection_range.start.line,
                item.selection_range.start.character,
            )
        })
        .collect();

    starts.sort_unstable();

    assert_eq!(starts, [(2, 3), (10, 3), (15, 3)]);
}

#[test]
fn should_not_list_other_definitions_of_an_override_as_its_callers() {
    let project = OverrideProject::load(ANIMALS);
    let items = project.prepare_call_hierarchy(2);

    assert_eq!(items.len(), 1);
    assert_eq!(
        project.incoming_calls(&items[0]),
        [("announce".to_owned(), vec![(11, 38)])]
    );
}
