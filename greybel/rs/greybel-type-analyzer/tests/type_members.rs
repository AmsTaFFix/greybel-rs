use crate::support::overrides::OverrideProject;
use crate::support::type_members::{LINE, MemberQuery};

#[test]
fn should_rename_a_member_of_a_value_with_the_type_it_is_stored_as() {
    let programs = [
        "item = {}\nitem.|front = 1\nshow(item)",
        "show({\"|front\": 1})",
        "show_all = function(_lines: list<Line>)\nend function\nitem = {}\nitem.|front = 1\nshow_all([item])",
        "add = function(lines: list<Line>)\n  item = {}\n  item.|front = 1\n  lines.push(item)\nend function",
        "add = function(lines: map<string, Line>, key)\n  item = {}\n  item.|front = 1\n  lines[key] = item\nend function",
        "type World\n  line: Line\nend type\nadd = function(world: World)\n  item = {}\n  item.|front = 1\n  world.line = item\nend function",
        "type World\n  lines: list<Line>\nend type\nadd = function(world: World)\n  item = {}\n  item.|front = 1\n  world.lines.push(item)\nend function",
        "type World\n  lines: list<Line>\nend type\nadd = function(world: World)\n  lines = world.lines\n  lines.push({\"|front\": 1})\nend function",
        "type World\n  line: Line\nend type\nadd = function(_world: World)\nend function\nadd({\"line\": {\"|front\": 1}})",
        "type World\n  create: function(): Line\nend type\nadd = function(_world: World)\nend function\ncreate = function()\n  return {\"|front\": 1}\nend function\nadd({\"create\": @create})",
        "create = function(): Line\n  item = {}\n  item.|front = 1\n  return item\nend function",
        "create = function(item: Line = {\"|front\": 1})\n  return item\nend function",
        "let item: Line = {\"|front\": 1}",
        "let item: Line = null\nitem = {\"|front\": 1}",
        "update = function(line: Line)\n  line = {\"|front\": 1}\n  return line\nend function",
        "Wall = {}\nWall.|front = 1\nshow(new Wall)",
        "class Wall\n  init = function()\n    self.|front = 1\n  end function\nend class\nshow(new Wall)",
        "class Wall implements Line\n  |front = 1\nend class",
        "type Wall extends Line\n  |front: number\nend type",
        "lines = []\nadd = function(_lines: list<Line>)\nend function\nadd(lines)\nlines.push({\"|front\": 1})",
        "lines = {}\nadd = function(_lines: map<string, Line>)\nend function\nadd(lines)\nlines.top = {\"|front\": 1}",
        "type World\n  lines: list<Line>\nend type\nadd = function(world: World)\n  lines = []\n  world.lines = lines\n  lines.push({\"|front\": 1})\nend function",
        "type World\n  lines: list<Line>\nend type\nadd = function(world: World)\n  lines = [null]\n  world[\"lines\"] = lines\n  lines[0] = {\"|front\": 1}\nend function",
        "let all_lines: list<Line> = []\nlines = []\nall_lines = lines\nlines.push({\"|front\": 1})",
        "add = function(rows: list<list<Line>>)\n  row = []\n  rows.push(row)\n  row.push({\"|front\": 1})\nend function",
        "lines = []\nadd = function(_lines: list<Line>)\nend function\nadd((lines))\nlines.push({\"|front\": 1})",
        "type World\n  lines: list<Line>\nend type\nadd = function(world: World)\n  lines = []\n  world.lines = (lines)\n  lines.push({\"|front\": 1})\nend function",
        "add = function(_lines: list<Line>)\nend function\nlines = []\nadd(lines)\nif rnd > 0.5 then\n  lines = [0]\nend if\nlines.push({\"|front\": 1})",
        "add = function(_lines: list<Line>)\nend function\nlines = []\nadd(lines)\nfor _i in range(1, 3)\n  lines.push({\"|front\": 1})\n  lines = [0]\nend for",
        "lines = []\nadd = function(_lines: list<Line>)\nend function\nfill = function()\n  lines.push({\"|front\": 1})\nend function\nadd(lines)\nfill",
        "lines = []\nadd = function(_lines: list<Line>)\nend function\nfill = function()\n  lines.push({\"|front\": 1})\nend function\nfill\nadd(lines)",
        "add = function(_lines: list<Line>)\nend function\nworld = {}\nworld.lines = []\nadd(world.lines)\nworld.lines.push({\"|front\": 1})",
        "add = function(_lines: list<Line>)\nend function\nclass World\n  constructor()\n    self.lines = []\n    add(self.lines)\n  end function\n  fill()\n    self.lines.push({\"|front\": 1})\n  end function\nend class\nWorld.create.fill",
        "add = function(_lines: list<Line>)\nend function\nlines = []\nif rnd > 0.5 then\n  add(lines)\nelse\n  lines = []\nend if\nlines.push({\"|front\": 1})",
        "add = function(_lines: list<Line>)\nend function\nlines = []\nstore = function()\n  add(lines)\nend function\nstore\nlines.push({\"|front\": 1})",
        "add = function(_lines: list<Line>)\nend function\nlines = []\nadd(lines)\nreset = function()\n  if rnd > 0.5 then globals.lines = []\nend function\nreset\nlines.push({\"|front\": 1})",
        "type Wall\n  |front: number\nend type\nconvert = function(wall: Wall): Line\n  return wall\nend function",
    ];

    for program in programs {
        let source = format!("{LINE}\n{program}");
        let line_count = source[..source.rfind('|').expect("a mark")]
            .matches('\n')
            .count();
        let line = u32::try_from(line_count).expect("the line fits u32") + 1;
        let query = MemberQuery::load(&source);

        assert_eq!(query.references(), vec![vec![2, 5, line]; 3], "{program}");
        assert_eq!(query.rename(), vec![vec![2, 5, line]; 3], "{program}");
    }
}

#[test]
fn should_not_rename_a_same_named_member_that_no_program_stores_as_the_type() {
    let programs = [
        "item = {}\nitem.|front = 1",
        "item = {\"|front\": 1}\nprint item.front",
        "print_all = function(_items: map<string, number>)\nend function\nprint_all({\"|front\": 1})",
        "type Wall\n  |front: number\nend type",
        "type Door\n  side: number\nend type\nopen = function(_door: Door)\nend function\nopen({\"side\": 1, \"|front\": 1})",
        "let items: list<number> = []\nitems.push({\"|front\": 1})",
        "add = function(_lines: list<Line>)\nend function\nitems = []\nadd(items)\nitems = []\nitems.push({\"|front\": 1})",
        "add = function(_lines: list<Line>)\nend function\nitems = []\nadd(items)\nif rnd > 0.5 then\n  items = [0]\nelse\n  items = [1]\nend if\nitems.push({\"|front\": 1})",
        "add = function(_lines: list<Line>)\nend function\nitems = []\nif rnd > 0.5 then\n  add(items)\n  items = []\nend if\nitems.push({\"|front\": 1})",
        "add = function(_lines: list<Line>)\nend function\nitems = []\nif rnd > 0.5 then\n  add(items)\n  items = []\nelse\n  print 1\nend if\nitems.push({\"|front\": 1})",
        "add = function(_lines: list<Line>)\nend function\nitems = []\nfor _i in range(1, 3)\n  add(items)\n  items = []\nend for\nitems.push({\"|front\": 1})",
        "type World\n  lines: list<Line>\nend type\nadd = function(world: World, key)\n  items = []\n  world[key] = items\n  items.push({\"|front\": 1})\nend function",
    ];

    for program in programs {
        let source = format!("{LINE}\n{program}");
        let query = MemberQuery::load(&source);

        for lines in &query.references()[..2] {
            assert_eq!(*lines, [2, 5], "{program}");
        }

        assert!(!query.rename()[2].contains(&2), "{program}");
    }
}

#[test]
fn should_rename_a_member_of_every_instance_of_a_generic_type() {
    let query = MemberQuery::load(
        "type Box<V>
  |front: V
end type
show_number = function(box: Box<number>)
  print box.|front
end function
show_text = function(box: Box<string>)
  print box.|front
end function
show_number({\"|front\": 1})",
    );

    assert_eq!(query.references(), vec![vec![2, 5, 8, 10]; 4]);
    assert_eq!(query.rename(), vec![vec![2, 5, 8, 10]; 4]);
}

#[test]
fn should_rename_a_member_with_its_name_in_a_type_comment() {
    let query = MemberQuery::load(
        "// @type Line
// @property {readonly number} |front The front side.
// @type Wall
// @property {number} [side.|front]
// @function |front
// @returns {number}
show = function(line: Line)
  print line.|front
end function
show_wall = function(wall: Wall)
  print wall.side.|front
  print wall.|front
end function",
    );

    assert_eq!(
        query.rename(),
        [
            vec![2, 8],
            vec![4, 11],
            vec![5, 12],
            vec![2, 8],
            vec![4, 11],
            vec![5, 12]
        ]
    );
}

#[test]
fn should_name_the_type_that_links_a_member() {
    let project =
        OverrideProject::load(&format!("{LINE}\nitem = {{}}\nitem.|front = 1\nshow(item)"));

    assert_eq!(
        project.group_members(0),
        [(
            "item.front".to_owned(),
            (8, 6),
            Some(("Line".to_owned(), (8, 6)))
        )]
    );
}

#[test]
fn should_link_a_value_to_the_variant_of_a_union_that_it_matches() {
    let query = MemberQuery::load(
        "type Wall
  |front: number
  height: number
end type
type Door
  |front: number
  handle: number
  color?: string
end type
show = function(_item: Wall || Door)
end function
show({\"|front\": 1, \"height\": 2})
show({\"|front\": 1, \"handle\": 2})",
    );

    assert_eq!(
        query.rename(),
        [vec![2, 12], vec![6, 13], vec![2, 12], vec![6, 13]]
    );
}

#[test]
fn should_rename_the_string_keys_of_a_member_with_their_quotes() {
    let member_source = "type Line
  front: number
end type
show = function(line: Line)
  if line.hasIndex(\"front\") and hasIndex(line, \"front\") then print line[\"front\"]
  if line.hasIndex((\"front\")) then print line[(\"front\")]
  line[\"front\"] = 2
  line[(\"front\")] = 3
  line.remove(\"front\")
  remove(line, \"front\")
end function
show({\"front\": 1})
show({(\"front\"): 1})
";
    let other_source = "front = [\"front\"]
print front.indexOf(\"front\")
print \"front side\".remove(\"front\")";
    let source = format!("{member_source}{other_source}");
    let marks = source
        .replace("\"front\"", "\"|front\"")
        .replacen(" front:", " |front:", 1);
    let renamed_source = member_source.replace("front", "side") + other_source;
    let project = OverrideProject::load(&marks);

    for mark in 0..12 {
        assert_eq!(
            project.rename_source(mark, &source, "side"),
            renamed_source,
            "{mark}"
        );
    }

    for mark in 12..15 {
        assert_eq!(project.prepare_rename(mark), None, "{mark}");
    }
}

#[test]
fn should_offer_the_string_keys_of_a_value_with_an_unknown_type() {
    let project = OverrideProject::load(&format!(
        "{LINE}
show = function(item: map)
  if item.hasIndex(\"front\") then print item[\"front\"]
  front = \"side\"
  print item[front]
end function"
    ));

    assert_eq!(project.possible_references(0), [(8, 21), (8, 46)]);
}

#[test]
fn should_not_link_a_computed_key_to_a_member() {
    let source = "type Line
  front: number
end type
show = function(line: Line)
  name = \"front\"
  print line[name]
  if line.hasIndex(name) then line.remove(name)
  print line[\"fr\" + \"ont\"]
  line[\"fr\" + \"ont\"] = 2
  print line.front
end function";
    let marks = source
        .replace("line[name]", "line[na|me]")
        .replace("line.front", "line.fr|ont");
    let project = OverrideProject::load(&marks);

    assert_eq!(project.definition(0), [(5, 3)]);
    assert_eq!(
        project.rename_source(1, source, "side"),
        source
            .replace("  front:", "  side:")
            .replace("line.front", "line.side")
    );
}

#[test]
fn should_refuse_to_rename_a_key_that_is_not_a_name() {
    let project = OverrideProject::load(
        "scores = {|1: 2}
scores[|1] = 3
scores[\"a\" |+ \"b\"] = 4
print scores[|1]",
    );

    for index in 0..4 {
        assert_eq!(project.prepare_rename(index), None, "{index}");
    }
}

#[test]
fn should_not_offer_the_argument_of_a_function_with_the_name_of_a_map_method() {
    let project = OverrideProject::load(&format!(
        "{LINE}
remove = function(_item, name)
  return name
end function
show_item = function(item)
  print remove(item, \"front\")
  print item.remove(\"front\")
end function"
    ));

    assert_eq!(project.possible_references(0), [(12, 22)]);
}
