use greybel_type_analyzer::Dialect;

use crate::support::member_references::{LAUNCHER, MAIN, MemberProject, SAVE_SLOTS};
use crate::support::with_document;
use crate::support::workspace::message_texts;

fn places<const N: usize>(places: [(&str, u32, u32); N]) -> Vec<(String, u32, u32)> {
    places
        .iter()
        .map(|&(path, line, character)| (path.to_owned(), line, character))
        .collect()
}

#[test]
fn should_find_a_method_called_through_a_field_set_from_a_constructor_parameter() {
    let project = MemberProject::load(&[
        ("/save_slots.src", SAVE_SLOTS),
        ("/launcher.src", LAUNCHER),
        ("/main.src", MAIN),
    ]);

    assert_eq!(
        project.references(),
        places([("/launcher.src", 9, 21), ("/save_slots.src", 7, 11)])
    );
    assert_eq!(project.possible_references(), places([]));
}

#[test]
fn should_type_a_parameter_by_a_param_tag_naming_a_map_of_an_imported_module() {
    let project = MemberProject::load(&[
        ("/save_slots.src", SAVE_SLOTS),
        (
            "/tools.src",
            "#import save_slots from \"save_slots.src\"
// @param {SaveSlots} slots
export clear = function(slots)
  return slots.remove(1)
end function
// @param {save_slots.SaveSlots} slots
export clear_all = function(slots)
  return slots.remove(2)
end function",
        ),
        (
            "/main.src",
            "#import tools from \"tools.src\"\nprint tools.clear",
        ),
    ]);

    assert_eq!(
        project.references(),
        places([
            ("/save_slots.src", 7, 11),
            ("/tools.src", 4, 16),
            ("/tools.src", 8, 16)
        ])
    );
    assert_eq!(
        message_texts(&project.workspace, "/tools.src"),
        Vec::<String>::new()
    );
}

#[test]
fn should_report_param_and_returns_tags_without_effect() {
    let source = "// @param {SaveSlot} slots
// @param {list<T>} items
// @param {number} count
// @returns {Item}
take = function(slots, items)
  print slots
  return items[0]
end function

// @param {number} count

print 1";
    let workspace = with_document(Dialect::Greybel, source);

    assert_eq!(
        message_texts(&workspace, "/main.src"),
        [
            "Cannot find the type \"SaveSlot\".",
            "\"count\" is not a parameter of this function.",
            "Cannot find the type \"Item\".",
            "@param and @returns need the comment directly above a function.",
        ]
    );
}

#[test]
fn should_list_uses_on_receivers_of_unknown_type_as_possible_uses() {
    let project = MemberProject::load(&[
        ("/save_slots.src", SAVE_SLOTS),
        (
            "/main.src",
            "#import save_slots from \"save_slots.src\"
Other = {}
Other.remove = function(slot)
  return slot
end function
clear = function(target)
  other = new Other
  print other.remove(1) + [1, 2].remove(0)
  return target.remove(3)
end function
slots = save_slots.SaveSlots.create(\"saves\")
print slots.remove(2)",
        ),
    ]);

    assert_eq!(
        project.references(),
        places([("/main.src", 12, 13), ("/save_slots.src", 7, 11)])
    );
    assert_eq!(
        project.possible_references(),
        places([("/main.src", 9, 17)])
    );
    assert_eq!(
        project.rename("delete"),
        (
            places([("/main.src", 12, 13), ("/save_slots.src", 7, 11)]),
            places([("/main.src", 9, 17)])
        )
    );
}

#[test]
fn should_not_list_data_assignments_or_maps_without_functions_as_possible_uses_of_a_method() {
    let project = MemberProject::load(&[
        ("/save_slots.src", SAVE_SLOTS),
        (
            "/main.src",
            "#import save_slots from \"save_slots.src\"
// @param {map<number,string>} names
clear = function(target, enemy, names)
  names.remove(2)
  enemy.remove = 1
  enemy.remove = enemy.remove + 1
  enemy.remove = enemy.remove * target.scale
  if enemy.remove < 1 then enemy.remove = \"done\"
  return target.remove(3)
end function",
        ),
    ]);

    assert_eq!(
        project.possible_references(),
        places([
            ("/main.src", 6, 24),
            ("/main.src", 7, 24),
            ("/main.src", 8, 12),
            ("/main.src", 9, 17)
        ])
    );
}

#[test]
fn should_keep_data_assignments_as_possible_uses_of_a_data_member() {
    let project = MemberProject::load(&[
        (
            "/settings.src",
            "export Settings = {}
Settings.|speed = 2",
        ),
        (
            "/main.src",
            "#import settings from \"settings.src\"
reset = function(target)
  target.speed = 1
  print target.speed + 1
end function",
        ),
    ]);

    assert_eq!(
        project.possible_references(),
        places([("/main.src", 3, 10), ("/main.src", 4, 16)])
    );
}

#[test]
fn should_not_list_uses_in_a_file_included_for_its_types_only() {
    let project = MemberProject::load(&[
        (
            "/menu.src",
            "export Menu = {}
Menu.|send = function(message)
  return message
end function",
        ),
        (
            "/network.src",
            "relay = function(target)
  return target.send(1)
end function",
        ),
        (
            "/main.src",
            "#import menu from \"menu.src\"
#include type \"network.src\"
print menu.Menu.send(1)",
        ),
    ]);

    assert_eq!(project.possible_references(), places([]));
}
