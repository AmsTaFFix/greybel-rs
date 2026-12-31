use crate::support::overrides::OverrideProject;
use crate::support::shared_calls::{
    BASE_CALL, BUILTIN_CALL, BUILTIN_UNION, COMBATANTS, SEPARATE_CALLS, TALK, TWO_CALLS, UNION,
    UNKNOWN_RECEIVER,
};

#[test]
fn should_rename_methods_that_one_call_reaches_in_unrelated_classes() {
    let project = OverrideProject::load(TALK);
    let locations = [(6, 2), (16, 2), (22, 15)];

    assert_eq!(project.references(0), locations);
    assert_eq!(project.rename(0, "meow"), locations);
    assert_eq!(project.rename(1, "meow"), locations);
    assert_eq!(project.rename(2, "meow"), locations);
}

#[test]
fn should_list_the_other_definitions_with_the_call_that_links_them() {
    let project = OverrideProject::load(TALK);
    let call = Some(("thing.describe".to_owned(), (22, 15)));

    assert_eq!(
        project.group_members(0),
        [("Robot.describe".to_owned(), (16, 2), call.clone())]
    );
    assert_eq!(
        project.group_members(2),
        [
            ("Cat.describe".to_owned(), (6, 2), call.clone()),
            ("Robot.describe".to_owned(), (16, 2), call)
        ]
    );
}

#[test]
fn should_link_sibling_methods_under_a_base_without_the_method() {
    let project = OverrideProject::load(COMBATANTS);
    let locations = [(3, 19), (7, 3), (12, 3)];

    assert_eq!(project.rename(0, "suffer"), locations);
    assert_eq!(project.rename(1, "suffer"), locations);
}

#[test]
fn should_link_definitions_through_several_calls_transitively() {
    let project = OverrideProject::load(TWO_CALLS);
    let locations = [(2, 3), (7, 3), (12, 3), (17, 16), (20, 16)];

    assert_eq!(project.rename(0, "call"), locations);
    assert_eq!(project.rename(1, "call"), locations);
    assert_eq!(
        project.group_members(0),
        [
            (
                "Robot.describe".to_owned(),
                (7, 3),
                Some(("thing.describe".to_owned(), (17, 16)))
            ),
            (
                "Parrot.describe".to_owned(),
                (12, 3),
                Some(("thing.describe".to_owned(), (20, 16)))
            )
        ]
    );
}

#[test]
fn should_link_the_methods_of_a_union_parameter() {
    let project = OverrideProject::load_at(UNION, &[(2, 3)]);

    assert_eq!(project.rename(0, "call"), [(2, 3), (7, 3), (13, 16)]);
}

#[test]
fn should_link_subclass_methods_called_on_self_in_a_base_class() {
    let project = OverrideProject::load(BASE_CALL);

    assert_eq!(project.rename(0, "call"), [(3, 17), (7, 3), (12, 3)]);
}

#[test]
fn should_keep_same_named_methods_without_a_shared_call_apart() {
    let project = OverrideProject::load(SEPARATE_CALLS);

    assert_eq!(project.rename(0, "call"), [(2, 3), (11, 18)]);
    assert_eq!(project.group_members(0), []);
}

#[test]
fn should_keep_a_use_on_an_unknown_receiver_possible() {
    let project = OverrideProject::load(UNKNOWN_RECEIVER);

    assert_eq!(project.rename(0, "call"), [(2, 3), (14, 18)]);
    assert_eq!(project.possible_references(0), [(12, 16)]);
}

#[test]
fn should_report_a_use_that_also_reaches_a_builtin_method() {
    let project = OverrideProject::load(BUILTIN_CALL);

    assert_eq!(
        project.builtin_uses(0),
        [("target.push".to_owned(), (10, 10), vec!["list".to_owned()])]
    );
    assert_eq!(project.references(0), [(5, 3), (10, 10)]);
}

#[test]
fn should_report_a_union_use_that_also_reaches_a_builtin_method() {
    let project = OverrideProject::load_at(BUILTIN_UNION, &[(2, 3)]);

    assert_eq!(
        project.builtin_uses(0),
        [("target.push".to_owned(), (8, 10), vec!["list".to_owned()])]
    );
}
