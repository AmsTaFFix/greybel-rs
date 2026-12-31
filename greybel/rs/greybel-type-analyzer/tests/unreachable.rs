use crate::support::unreachable::{
    CHARACTER, CHARACTER_MAIN, GEAR, HELPERS, MAIN, MAIN_WITH_IMPORT, POTION, PlaceList,
    ProjectWorkspace,
};

fn to_places(places: &[(&str, u32, u32)]) -> PlaceList {
    places
        .iter()
        .map(|&(path, line, character)| (path.to_owned(), line, character))
        .collect()
}

#[test]
fn should_list_uses_in_unreachable_files_as_possible_uses() {
    let project = ProjectWorkspace::load(&[
        ("/main.src", MAIN),
        ("/potion.src", POTION),
        ("/helpers.src", HELPERS),
    ]);
    let references = to_places(&[("/main.src", 8, 2), ("/main.src", 14, 38)]);
    let possible = to_places(&[
        ("/helpers.src", 2, 16),
        ("/potion.src", 2, 17),
        ("/potion.src", 7, 16),
    ]);

    assert_eq!(project.references(0), references);
    assert_eq!(project.possible_references(0), possible);
    assert_eq!(project.rename(0, "worn"), (references, possible));
}

#[test]
fn should_keep_the_uses_of_an_imported_module() {
    let project =
        ProjectWorkspace::load(&[("/main.src", MAIN_WITH_IMPORT), ("/potion.src", POTION)]);

    assert_eq!(
        project.references(0),
        to_places(&[
            ("/main.src", 9, 2),
            ("/main.src", 15, 38),
            ("/potion.src", 7, 16)
        ])
    );
    assert_eq!(
        project.possible_references(0),
        to_places(&[("/potion.src", 2, 17)])
    );
}

#[test]
fn should_find_uses_in_an_unreachable_module_that_imports_the_class() {
    let project = ProjectWorkspace::load(&[
        ("/main.src", CHARACTER_MAIN),
        ("/character.src", CHARACTER),
        ("/gear.src", GEAR),
    ]);

    assert_eq!(
        project.references(0),
        to_places(&[
            ("/character.src", 6, 3),
            ("/gear.src", 4, 16),
            ("/gear.src", 7, 33),
            ("/main.src", 2, 31)
        ])
    );
}
