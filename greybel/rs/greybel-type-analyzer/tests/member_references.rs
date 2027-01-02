use greybel_core::Position;
use greybel_type_analyzer::Dialect;

use crate::support::member_references::{
    LAUNCHER, MAIN, MemberProject, SAVE_SLOTS, TOOL, TOOL_REPLACEMENT, log_read_uses, member_places,
};
use crate::support::with_document;
use crate::support::workspace::message_texts;

#[test]
fn should_find_a_method_called_through_a_field_set_from_a_constructor_parameter() {
    let project = MemberProject::load(&[
        ("/save_slots.src", SAVE_SLOTS),
        ("/launcher.src", LAUNCHER),
        ("/main.src", MAIN),
    ]);

    assert_eq!(
        project.references(),
        member_places([("/launcher.src", 9, 21), ("/save_slots.src", 7, 11)])
    );
    assert_eq!(project.possible_references(), member_places([]));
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
        member_places([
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
        member_places([("/main.src", 12, 13), ("/save_slots.src", 7, 11)])
    );
    assert_eq!(
        project.possible_references(),
        member_places([("/main.src", 9, 17)])
    );
    assert_eq!(
        project.rename("delete"),
        (
            member_places([("/main.src", 12, 13), ("/save_slots.src", 7, 11)]),
            member_places([("/main.src", 9, 17)])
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
        member_places([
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
        member_places([("/main.src", 3, 10), ("/main.src", 4, 16)])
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

    assert_eq!(project.possible_references(), member_places([]));
}

#[test]
fn should_find_uses_of_a_method_whose_object_a_program_replaces() {
    let uses = [
        ("print Tool.run", 2, 12),
        ("print (new Tool).run", 2, 18),
        ("tools = [Tool]\nprint tools[0].run", 3, 16),
        ("for tool in [Tool]\n  print tool.run\nend for", 3, 14),
        ("box = {\"tool\": Tool}\nprint box.tool.run", 3, 16),
        (
            "use = function(object)\n  return object.run\nend function\nuse(Tool)",
            3,
            17,
        ),
    ];

    for (code, line, character) in uses {
        let part = format!("#include_once \"tool.src\"\n{code}");
        let project = MemberProject::load(&[
            ("/tool.src", TOOL),
            ("/part.src", &part),
            ("/main.src", TOOL_REPLACEMENT),
        ]);
        let locations = member_places([("/part.src", line, character), ("/tool.src", 2, 6)]);

        assert_eq!(project.references(), locations, "{code}");
        assert_eq!(
            project.rename("start"),
            (locations, member_places([])),
            "{code}"
        );
    }
}

#[test]
fn should_find_uses_through_a_value_a_program_replaces() {
    let values = [
        (
            "tools = [new Tool]",
            "tools = [{}]",
            "print tools[0].run",
            16,
        ),
        (
            "box = {\"tool\": new Tool}",
            "box = {\"tool\": {}}",
            "print box[\"tool\"].run",
            19,
        ),
        (
            "box = {\"tools\": [new Tool]}",
            "box = {\"tools\": [{}]}",
            "print box.tools[0].run",
            20,
        ),
        (
            "create = function()\n  return new Tool\nend function",
            "create = function()\n  return {}\nend function",
            "print create.run",
            14,
        ),
    ];

    for (value, replacement, code, character) in values {
        let tool = format!("{TOOL}\n{value}");
        let part = format!("#include_once \"tool.src\"\n{code}");
        let main = format!("#include_once \"tool.src\"\n{replacement}\n#include_once \"part.src\"");
        let project = MemberProject::load(&[
            ("/tool.src", &tool),
            ("/part.src", &part),
            ("/main.src", &main),
        ]);
        let locations = member_places([("/part.src", 2, character), ("/tool.src", 2, 6)]);

        assert_eq!(project.references(), locations, "{code}");
        assert_eq!(
            project.rename("start"),
            (locations, member_places([])),
            "{code}"
        );
    }
}

#[test]
fn should_find_uses_in_a_function_called_with_an_object_a_program_replaces() {
    let project = MemberProject::load(&[
        ("/tool.src", TOOL),
        (
            "/use.src",
            "use = function(object)\n  return object.run\nend function",
        ),
        (
            "/part.src",
            "#include_once \"tool.src\"\n#include_once \"use.src\"\nuse(Tool)",
        ),
        ("/main.src", TOOL_REPLACEMENT),
    ]);

    assert_eq!(
        project.references(),
        member_places([("/tool.src", 2, 6), ("/use.src", 2, 17)])
    );
}

#[test]
fn should_find_uses_in_a_function_a_program_calls_with_many_classes() {
    let classes: Vec<String> = (0..8)
        .map(|index| {
            format!(
                "Class{index} = {{}}
Class{index}.run = function()
  return {index}
end function
use(new Class{index})"
            )
        })
        .collect();
    let classes = classes.join("\n");
    let main = format!("#include_once \"use.src\"\n{classes}\n#include_once \"part.src\"");
    let project = MemberProject::load(&[
        ("/tool.src", TOOL),
        (
            "/use.src",
            "use = function(object)\n  return object.run\nend function",
        ),
        (
            "/part.src",
            "#include_once \"tool.src\"\n#include_once \"use.src\"\nuse(new Tool)",
        ),
        ("/main.src", &main),
    ]);

    let mut locations: Vec<(String, u32, u32)> = (0..8)
        .map(|index| ("/main.src".to_owned(), 3 + 5 * index, 8))
        .collect();

    locations.extend(member_places([("/tool.src", 2, 6), ("/use.src", 2, 17)]));

    assert_eq!(project.references(), locations);
}

#[test]
fn should_list_but_not_rename_a_variable_used_as_a_member_key() {
    let project = MemberProject::load(&[(
        "/main.src",
        "side = {}
side.|upper = 1
side.lower = 2
for part in [\"upper\", \"lower\"]
  side[part] = 3
end for
print side.upper",
    )]);

    assert_eq!(
        project.references(),
        member_places([
            ("/main.src", 2, 6),
            ("/main.src", 5, 8),
            ("/main.src", 7, 12)
        ])
    );
    assert_eq!(
        project.rename("top"),
        (
            member_places([("/main.src", 2, 6), ("/main.src", 7, 12)]),
            member_places([])
        )
    );
}

#[test]
fn should_rename_a_variable_key_without_renaming_the_members() {
    let project = MemberProject::load(&[(
        "/main.src",
        "side = {}
side.upper = 1
for |part in [\"upper\", \"lower\"]
  side[part] = 3
end for",
    )]);
    let locations = member_places([("/main.src", 3, 5), ("/main.src", 4, 8)]);

    assert_eq!(project.references(), locations);
    assert_eq!(project.rename("key"), (locations, member_places([])));
}

#[test]
fn should_find_uses_of_a_member_of_an_object_that_a_call_creates() {
    let project = MemberProject::load(&[
        (
            "/player.src",
            "Player = {}
Player.show = function(text)
  self.message = text
end function
Player.create = function(name)
  player = new Player
  player.name = name
  player.message = \"\"
  return player
end function",
        ),
        (
            "/main.src",
            "#include_once \"player.src\"
print Player.create(\"neo\").|message",
        ),
    ]);

    assert_eq!(
        project.references(),
        member_places([
            ("/main.src", 2, 28),
            ("/player.src", 3, 8),
            ("/player.src", 8, 10)
        ])
    );
}

#[test]
fn should_find_uses_through_a_declared_map_that_a_program_writes_unknown_values_to() {
    let project = MemberProject::load(&[
        (
            "/map.src",
            "type Line
  front: number
end type
type World
  changes: map<number, Line>
end type
read = function(line: Line)
  return line.|front
end function",
        ),
        (
            "/view.src",
            "#include type \"map.src\"
draw = function(world: World)
  for line in world.changes.values
    print line.front
  end for
end function",
        ),
        (
            "/switches.src",
            "#include type \"map.src\"
restore = function(world: World, switches: list<map>)
  for switch in switches
    world.changes[switch.index] = switch.line
  end for
end function",
        ),
        (
            "/main.src",
            "#include_once \"map.src\"
#include_once \"switches.src\"
#include_once \"view.src\"",
        ),
    ]);

    assert_eq!(
        project.references(),
        member_places([
            ("/map.src", 2, 3),
            ("/map.src", 8, 15),
            ("/view.src", 4, 16)
        ])
    );
}

#[test]
fn should_find_references_through_commented_import_and_template_string() {
    let provider = greybel_documents_memory_provider::MemoryProvider::from_iter([
        ("/lib.src", "export level = 1\n"),
        (
            "/comment_import.src",
            "//import {level as depth} from \"lib.src\"\nprint depth\n",
        ),
        (
            "/template_use.src",
            "#import {level} from \"lib.src\"\nprint $\"http://example.com/{level}\"\n",
        ),
    ]);
    let workspace = crate::support::workspace::load(
        Dialect::Greybel,
        &provider,
        &["/lib.src", "/comment_import.src", "/template_use.src"],
    );
    let files: Vec<String> = greybel_type_analyzer::Analyzer::new(&workspace)
        .references(
            &crate::support::uri("/lib.src"),
            greybel_core::Position::new(1, 8),
        )
        .into_iter()
        .map(|location| location.uri.path().to_owned())
        .collect();

    assert!(files.iter().any(|path| path == "/lib.src"), "{files:?}");
    assert!(
        files.iter().any(|path| path == "/comment_import.src"),
        "{files:?}"
    );
    assert!(
        files.iter().any(|path| path == "/template_use.src"),
        "{files:?}"
    );
}

#[test]
fn should_find_references_for_escaped_quote_string_map_keys_across_files() {
    let project = MemberProject::load(&[
        ("/cfg.src", "cfg = {\"a\"\"|b\": 1}\n"),
        ("/main.src", "#include \"cfg.src\"\nprint cfg[\"a\"\"b\"]\n"),
    ]);

    assert_eq!(
        project.references(),
        member_places([("/cfg.src", 1, 9), ("/main.src", 2, 12)])
    );
}

#[test]
fn should_find_member_references_when_receiver_is_typed_by_an_importer() {
    let provider = greybel_documents_memory_provider::MemoryProvider::from_iter([
        (
            "/base.src",
            "Base = {}\nBase.run = function()\n  return 1\nend function\n",
        ),
        (
            "/util.src",
            "#include \"base.src\"\nprocess = function(item)\n  return item.run()\nend function\n",
        ),
        ("/app.src", "#include \"util.src\"\nprocess(new Base)\n"),
    ]);
    let workspace = crate::support::workspace::load(Dialect::Greybel, &provider, &["/app.src"]);
    let refs: Vec<(String, u32, u32)> = greybel_type_analyzer::Analyzer::new(&workspace)
        .references(
            &crate::support::uri("/util.src"),
            greybel_core::Position::new(3, 15),
        )
        .into_iter()
        .map(|location| {
            (
                location.uri.path().to_owned(),
                location.range.start.line,
                location.range.start.character,
            )
        })
        .collect();

    assert_eq!(
        refs,
        member_places([("/base.src", 2, 6), ("/util.src", 3, 15)])
    );
}

#[test]
fn should_find_member_definition_on_importer_defined_global_past_other_importers() {
    let provider = greybel_documents_memory_provider::MemoryProvider::from_iter([
        (
            "/service.src",
            "Service = {}\nService.ping = function()\n  return 1\nend function\n",
        ),
        (
            "/lib.src",
            "#include \"service.src\"\nuse = function()\n  return app.ping()\nend function\n",
        ),
        ("/a_empty.src", "#include \"lib.src\"\nprint 1\n"),
        (
            "/z_host.src",
            "#include \"lib.src\"\napp = new Service\nuse()\n",
        ),
    ]);
    let workspace = crate::support::workspace::load(
        Dialect::Greybel,
        &provider,
        &["/a_empty.src", "/z_host.src"],
    );
    let definitions: Vec<(String, u32)> = greybel_type_analyzer::Analyzer::new(&workspace)
        .definition(
            &crate::support::uri("/lib.src"),
            greybel_core::Position::new(3, 14),
        )
        .into_iter()
        .map(|location| (location.uri.path().to_owned(), location.range.start.line))
        .collect();

    assert_eq!(definitions, [("/service.src".to_owned(), 2)]);
}

#[test]
fn should_not_offer_void_or_null_typed_receivers_as_possible_uses() {
    for tail in [
        "nop = function()\nend function\nprint nop.read",
        "// @returns {null}\ngive_null = function()\n  return null\nend function\nprint give_null.read",
        "row = null\nprint row.read",
        "// @param {null} row\nf = function(row)\n  return row.read\nend function",
        "// @vtype Box\n// @property {number} id\n\n// @param {Box|null} row\nf = function(row)\n  if row == null then return row.read\n  return 0\nend function",
        "stop = function()\n  exit(\"done\")\nend function\nprint stop.read",
    ] {
        let source =
            format!("Log = {{}}\nLog.read = function()\n  return 1\nend function\n\n{tail}\n");
        let workspace = with_document(Dialect::Greybel, &source);
        let analyzer = greybel_type_analyzer::Analyzer::new(&workspace);
        let target = crate::support::uri("/main.src");
        let position = greybel_core::Position::new(2, 5);
        let possible = analyzer.possible_references(&target, position);
        let edit = analyzer
            .rename(&target, position, "look")
            .expect("renameable");

        assert!(possible.is_empty(), "{tail}: {possible:?}");
        assert!(
            edit.possible_changes.is_empty(),
            "{tail}: {:?}",
            edit.possible_changes
        );
    }
}

#[test]
fn should_not_treat_unrelated_string_arguments_passed_with_a_map_as_possible_uses() {
    let project = MemberProject::load(&[(
        "/main.src",
        "Log = {}\nLog.|read = function()\n  return 1\nend function\nlabel = function(target, text)\n  return text\nend function\nprint label(Log, \"read\")\n",
    )]);
    let (_, possible_changes) = project.rename("look");

    assert_eq!(project.possible_references(), member_places([]));
    assert_eq!(possible_changes, member_places([]));
}

#[test]
fn should_offer_a_member_name_passed_in_a_call_with_its_map() {
    let project = MemberProject::load(&[(
        "/main.src",
        "Log = {}
Log.|read = function(box)
  return box
end function
File = {}
File.read = 1
replace = function(owner, name, value)
  old = owner[name]
  owner[name] = @value
  return @old
end function
replace(Log, \"read\", @print)
replace(File, \"read\", @print)
replace(Log, \"reads\", @print)
print(\"read\")
if Log.hasIndex(\"read\") then print(1)",
    )]);
    let (renamed, possible) = project.rename("look");

    assert_eq!(
        project.references(),
        member_places([("/main.src", 2, 5), ("/main.src", 16, 18)])
    );
    assert_eq!(
        project.passed_names(),
        member_places([("/main.src", 12, 15)])
    );
    assert_eq!(project.possible_references(), member_places([]));
    assert_eq!(renamed, project.references());
    assert_eq!(possible, member_places([]));
}

#[test]
fn should_offer_a_passed_member_name_only_if_the_function_uses_it_as_a_key_of_its_map() {
    for (body, count) in [
        ("return owner[name]", 1),
        ("return (owner)[(name)]", 1),
        ("owner[name] = 2", 1),
        ("map = owner\n  key = name\n  return map[key]", 1),
        ("return owner.hasIndex(name)", 1),
        ("return inner(name, owner)", 1),
        (
            "return function()\n    return owner[name]\n  end function",
            1,
        ),
        ("return name", 0),
        ("print \"read \" + name", 0),
        ("return File[name]", 0),
        ("return owner[\"read\"] + name", 0),
        ("return ignored(owner, name)", 0),
        ("return swapped(owner, name)", 0),
        ("return replace(owner, name)", 0),
        // What these do with the name is unknown.
        ("return missing(owner, name)", 0),
        ("saved.push([owner, name])", 0),
        ("name = \"other\"\n  return owner[name]", 0),
        ("owner = File\n  return owner[name]", 0),
        ("key = name\n  key = \"other\"\n  return owner[key]", 0),
        (
            "return function(name)\n    return owner[name]\n  end function",
            0,
        ),
    ] {
        let project = MemberProject::load(&[(
            "/main.src",
            &format!(
                "Log = {{}}\nLog.|read = 1\nFile = {{\"read\": 1}}\nsaved = []\ninner = function(name, owner)\n  return owner[name]\nend function\nswapped = function(name, owner)\n  return File[owner]\nend function\nignored = function(owner, name)\n  return [owner].len + name.len\nend function\nreplace = function(owner, name)\n  {body}\nend function\nreplace(Log, \"read\")\n"
            ),
        )]);

        assert_eq!(project.passed_names().len(), count, "{body}");
        assert_eq!(project.possible_references().len(), 0, "{body}");
    }
}

#[test]
fn should_refer_to_a_member_by_the_annotated_type_of_its_receiver() {
    for tail in [
        "// @param {Log} row\nf = function(row)\n  return row.read(1)\nend function",
        "// @param {Log|null} row\nf = function(row = null)\n  return row.read(1)\nend function",
        "// @returns {Log}\nf = function()\n  return nothing(1)\nend function\n\n\nprint f.read(1)",
    ] {
        let (references, possible, renamed) = log_read_uses(tail);

        assert_eq!(references.len(), 1, "{tail}");
        assert_eq!(possible, [] as [u32; 0], "{tail}");
        assert_eq!(renamed, references, "{tail}");
    }
}

#[test]
fn should_only_offer_a_member_use_whose_receiver_has_an_unknown_type() {
    for tail in [
        "f = function(row)\n  return row.read(1)\nend function",
        "// @param {any} row\nf = function(row)\n  return row.read(1)\nend function",
        "// @param {map} row\nf = function(row)\n  return row.read(1)\nend function",
        "// @param {Gone} row\nf = function(row)\n  return row.read(1)\nend function",
        "// @returns {map}\nf = function()\n  return nothing(1)\nend function\nprint f.read(1)",
        "// @returns {map|function}\nf = function()\n  return nothing(1)\nend function\nprint f.read(1)",
        "items = []\nprint items.pop.read(1)",
        "row = nothing(1)\nprint row.read(1)",
        "f = function(row = null)\n  return row.read(1)\nend function",
        "f = function(row = null)\n  if row != null then return row.read(1)\n  return 0\nend function",
        "f = function(row = null)\n  if row == null then return 0\n  return row.read(1)\nend function",
        "f = function(row = null)\n  if row then\n    print row.read(1)\n  end if\nend function",
    ] {
        let (references, possible, renamed) = log_read_uses(tail);

        assert_eq!(references, [] as [u32; 0], "{tail}");
        assert_eq!(possible.len(), 1, "{tail}");
        assert_eq!(renamed, [] as [u32; 0], "{tail}");
    }
}

#[test]
fn should_leave_out_a_member_use_whose_receiver_has_another_type() {
    for tail in [
        "// @param {number} row\nf = function(row)\n  return row.read\nend function",
        "Box = {}\nBox.read = 1\n// @param {Box} row\nf = function(row)\n  return row.read\nend function",
        "Box = {}\n// @param {Box|null} row\nf = function(row = null)\n  return row.read\nend function",
        "// @type Row\n// @property {number} read\n\n// @param {Row} row\nf = function(row)\n  return row.read\nend function",
        "row = {\"read\": 0}\nprint row.read",
        "row = {}\nprint row.read",
    ] {
        let (references, possible, renamed) = log_read_uses(tail);

        assert_eq!(references, [] as [u32; 0], "{tail}");
        assert_eq!(possible, [] as [u32; 0], "{tail}");
        assert_eq!(renamed, [] as [u32; 0], "{tail}");
    }
}

#[test]
fn should_offer_a_member_name_passed_with_its_map_to_a_method() {
    let project = MemberProject::load(&[
        (
            "/stub.src",
            "export Stub = {}\nStub.replace = function(self, owner, name)\n  return owner[name]\nend function\nStub.add = function(owner, name)\n  return self.replace(owner, name)\nend function",
        ),
        (
            "/main.src",
            "#import {Stub} from \"stub.src\"\nLog = {}\nLog.|read = 1\nStub.replace(Log, \"read\")\nStub.add(Log, \"read\")",
        ),
    ]);

    assert_eq!(
        project.passed_names(),
        member_places([("/main.src", 4, 20), ("/main.src", 5, 16)])
    );
}

#[test]
fn should_only_offer_uses_on_null_that_a_caller_can_replace() {
    for (tail, count) in [
        (
            "f = function(row = null)\n  g = function()\n    return row.read(1)\n  end function\n  return g\nend function",
            1,
        ),
        (
            "// @param row the row\nf = function(row = null)\n  return (row).read(1)\nend function",
            1,
        ),
        (
            "// @param {null} row\nf = function(row = null)\n  return row.read(1)\nend function",
            0,
        ),
        (
            "f = function()\n  row = null\n  return row.read(1)\nend function",
            0,
        ),
        (
            "f = function(row = null)\n  if row == null then return row.read(1)\n  return 0\nend function",
            0,
        ),
        (
            "f = function(row = null)\n  if row == null then\n    return 0\n  else\n    return row.read(1)\n  end if\nend function",
            1,
        ),
        // Only calls that are all visible and pass known values tell what a caller passes.
        (
            "f = function(row = null)\n  return row.read(1)\nend function\nf({\"id\": 1})",
            0,
        ),
        (
            "f = function(row = null)\n  return row.read(1)\nend function\nf",
            1,
        ),
        (
            "f = function(row = null)\n  return row.read(1)\nend function\nf({\"id\": 1})\nf(nothing(1))",
            1,
        ),
        (
            "f = function(row = null)\n  return row.read(1)\nend function\nf({\"id\": 1})\ng = @f",
            1,
        ),
        (
            "f = function(row = null)\n  print row.read(1)\nend function\nf(Log)",
            1,
        ),
        (
            "Box = {}\nBox.f = function(self, row = null)\n  return row.read(1)\nend function\nBox.f({\"id\": 1})",
            0,
        ),
        (
            "f = function(row = null)\n  return 1\nend function\nprint f.read(1)",
            0,
        ),
        (
            "// @returns {never}\nf = function()\n  exit(\"done\")\nend function\nprint f.read(1)",
            0,
        ),
    ] {
        let (references, possible, renamed) = log_read_uses(tail);

        assert_eq!(references, [] as [u32; 0], "{tail}");
        assert_eq!(possible.len(), count, "{tail}");
        assert_eq!(renamed, [] as [u32; 0], "{tail}");
    }
}

#[test]
fn should_offer_an_instance_field_passed_with_its_map_and_ignore_user_remove() {
    let instance_field = MemberProject::load(&[(
        "/main.src",
        "Log = {}\nLog.init = function()\n  self.|count = 0\nend function\nget = function(owner, key)\n  return owner[key]\nend function\n// @param {Log} row\nuse = function(row)\n  return get(row, \"count\")\nend function\n",
    )]);

    assert_eq!(
        instance_field.passed_names(),
        member_places([("/main.src", 10, 20)])
    );

    let user_remove = MemberProject::load(&[(
        "/main.src",
        "Log = {}\nLog.|read = 1\nremove = function(owner, label)\n  print label\nend function\nhelper = function(owner, name)\n  remove(owner, name)\nend function\nhelper(Log, \"read\")\n",
    )]);

    assert_eq!(user_remove.passed_names(), member_places([]));
}

#[test]
fn should_find_uses_whose_receiver_only_one_of_the_importers_types() {
    for (caller, other) in [
        // A variable of the importer, a member that it sets, and the parameters of a function and a method.
        ("app.ping()", "app = new Service"),
        ("host.service.ping()", "host.service = new Service"),
        (
            "use = function(item)\n  return item.ping()\nend function",
            "use(new Service)",
        ),
        (
            "tools = {}\ntools.use = function(item)\n  return item.ping()\nend function",
            "tools.use(new Service)",
        ),
    ] {
        let files = [
            (
                "/service.src",
                "Service = {}\nService.ping = function()\n  return 1\nend function\nhost = {}\n",
            ),
            ("/lib.src", &format!("#include \"service.src\"\n{caller}\n")),
            ("/a_empty.src", "#include \"lib.src\"\nprint 1\n"),
            (
                "/b_named.src",
                "#include \"lib.src\"\nprint \"app\"\nprint \"use\"\nprint \"service\"\n",
            ),
            ("/z_host.src", &format!("#include \"lib.src\"\n{other}\n")),
        ];
        let entries = ["/a_empty.src", "/b_named.src", "/z_host.src"];
        let project =
            MemberProject::load_entries(&files, &entries, ("/service.src", Position::new(2, 9)));
        let references = project.references();

        assert_eq!(references.len(), 2, "{caller}: {references:?}");

        let (renamed, possible) = project.rename("knock");

        assert_eq!(renamed, references, "{caller}");
        assert_eq!(possible, [], "{caller}");

        let (path, line, character) = &references[0];
        let from_use = MemberProject {
            target: (path.clone(), Position::new(*line, *character)),
            ..project
        };

        assert_eq!(path, "/lib.src");
        assert_eq!(from_use.references(), references, "{caller}");
    }
}

#[test]
fn should_find_references_of_names_in_block_comments_and_of_keys_that_are_not_names() {
    for (definition, other, count) in [
        ("class |Level\nend class", "// see {Level}", 2),
        (
            "cfg = {}\ncfg[\"|max-level\"] = 1",
            "print cfg[\"max-level\"]",
            2,
        ),
        ("|level = 1", "/* level */\nprint 1 /* level */", 1),
        ("|level = 1", "print 1 + /* // */ level", 2),
    ] {
        let project = MemberProject::load(&[
            ("/cfg.src", definition),
            ("/main.src", &format!("#include \"cfg.src\"\n{other}\n")),
        ]);
        let references = project.references();

        assert_eq!(references.len(), count, "{other}: {references:?}");
    }
}

#[test]
fn should_rename_a_use_that_only_a_program_without_the_name_gives_its_type() {
    const PROCESS: &str = "process = function(x)\n  return x.run\nend function";

    let mut failures = Vec::new();

    for (lib, first, second) in [
        (PROCESS, "print 1", "process(new Base)"),
        (PROCESS, "process({})", "process(new Base)"),
        (PROCESS, "process(null)", "process(new Base)"),
        (
            PROCESS,
            "Other = {}\nOther.run = 1\nprocess(new Other)",
            "process(new Base)",
        ),
        (PROCESS, "process({})", "f = @process\nf(new Base)"),
        (
            "process = function(x)\n  y = x\n  return y.run\nend function",
            "process({})",
            "process(new Base)",
        ),
        (
            "inner = function(x)\n  return x.run\nend function\nprocess = function(y)\n  return inner(y)\nend function",
            "process({})",
            "process(new Base)",
        ),
        (
            "process = function(holder)\n  return holder.item.run\nend function",
            "process({\"item\": {}})",
            "process({\"item\": new Base})",
        ),
        (
            "process = function(items)\n  for item in items\n    return item.run\n  end for\nend function",
            "process([{}])",
            "process([new Base])",
        ),
        (
            "current = {}\nprocess = function()\n  return current.run\nend function",
            "process",
            "current = new Base\nprocess",
        ),
        (
            "Tool = {}\nTool.process = function(x)\n  return x.run\nend function",
            "Tool.process({})",
            "Tool.process(new Base)",
        ),
        (
            "same = function(x)\n  return x\nend function\nprocess = function(x)\n  y = same(x)\n  return y.run\nend function",
            "process({})",
            "process(new Base)",
        ),
        (
            "// @vtype Runner\n// @property {function} run\n\n// @param {Runner} x\nprocess = function(x)\n  return x.run\nend function",
            "print 1",
            "process(new Base)",
        ),
    ] {
        let files = [
            (
                "/base.src",
                "Base = {}\nBase.run = function()\n  return 1\nend function\n",
            ),
            ("/lib.src", &format!("#include \"base.src\"\n{lib}\n")),
            ("/a.src", &format!("#include \"lib.src\"\n{first}\n")),
            ("/b.src", &format!("#include \"lib.src\"\n{second}\n")),
        ];
        let entries = ["/a.src", "/b.src"];
        let project =
            MemberProject::load_entries(&files, &entries, ("/base.src", Position::new(2, 6)));
        let (renamed, _) = project.rename("start");

        if !renamed.iter().any(|(path, ..)| path == "/lib.src") {
            failures.push((lib, first, second));
        }
    }

    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn should_search_a_file_that_another_program_reads_only_for_its_types() {
    let project = MemberProject::load_entries(
        &[
            ("/base.src", "Base = {}\nBase.run = 1\n"),
            ("/lib.src", "#include \"base.src\"\nprint Base.run\n"),
            (
                "/a.src",
                "#include \"base.src\"\n#include type \"lib.src\"\n#include type \"more.src\"\nprint 1\n",
            ),
            ("/more.src", "#include \"base.src\"\nprint Base.run\n"),
        ],
        &["/a.src"],
        ("/base.src", Position::new(2, 6)),
    );

    assert_eq!(
        project.references(),
        member_places([
            ("/base.src", 2, 6),
            ("/lib.src", 2, 12),
            ("/more.src", 2, 12)
        ])
    );
}

#[test]
fn should_refuse_a_name_that_only_a_program_without_the_old_name_has() {
    let project = MemberProject::load_entries(
        &[
            ("/base.src", "Base = {}\nBase.run = 1\n"),
            ("/a.src", "#include \"base.src\"\nprint Base.run\n"),
            (
                "/b.src",
                "#include \"base.src\"\nChild = new Base\nChild.start = 1\n",
            ),
        ],
        &["/a.src", "/b.src"],
        ("/base.src", Position::new(2, 6)),
    );

    assert!(project.has_name_conflict("start"));
    assert!(!project.has_name_conflict("begin"));
}
