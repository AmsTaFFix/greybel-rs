use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Analyzer, Dialect};

use crate::support::features::completion_labels;
use crate::support::type_scope::{
    annotation_reports, declaration_errors, hover_texts, hover_types, load_files,
    messages_with_code,
};
use crate::support::workspace::load;
use crate::support::{globals_in, uri, with_document};

const POINT: &str = "type Point\n  x: number\nend type\nexport origin = 1";

#[test]
fn should_see_the_types_of_an_imported_module() {
    let (workspace, positions) = load_files(&[
        (
            "/main.src",
            "#import lib from \"lib.src\"\nf = function(p: Point)\n  return |p.x\nend function",
        ),
        ("/lib.src", POINT),
    ]);

    assert_eq!(hover_texts(&workspace, &positions), ["p: Point"]);
}

#[test]
fn should_see_the_types_that_a_barrel_imports() {
    let (workspace, positions) = load_files(&[
        (
            "/main.src",
            "#import barrel from \"barrel.src\"\nf = function(p: Point)\n  return |p.x\nend function",
        ),
        (
            "/barrel.src",
            "#import lib from \"lib.src\"\nexport lib = lib",
        ),
        ("/lib.src", POINT),
    ]);

    assert_eq!(hover_texts(&workspace, &positions), ["p: Point"]);
}

#[test]
fn should_not_see_the_types_of_a_file_it_does_not_import() {
    let (workspace, _) = load_files(&[
        (
            "/main.src",
            "#import a from \"a.src\"\n#import { f } from \"b.src\"\ng = function(p: Point)\n  return p.x\nend function",
        ),
        ("/a.src", "#import lib from \"lib.src\"\nexport x = 1"),
        (
            "/b.src",
            "export f = function(p: Point)\n  return p.x\nend function",
        ),
        ("/lib.src", POINT),
    ]);

    assert_eq!(
        globals_in(&workspace, "/main.src", &["f", "g"]),
        ["function(p: Point): any", "function(p: Point): number"]
    );
}

#[test]
fn should_share_types_between_a_file_and_the_files_it_includes() {
    let (workspace, positions) = load_files(&[
        (
            "/main.src",
            "#include \"types.src\"\n#include \"helper.src\"\ntype Size = number\nf = function(p: Point)\n  return |p\nend function",
        ),
        ("/types.src", "type Point\n  x: number\nend type"),
        (
            "/helper.src",
            "g = function(s: Size)\n  return |s\nend function",
        ),
    ]);

    assert_eq!(
        hover_texts(&workspace, &positions),
        ["p: Point", "s: number"]
    );
}

#[test]
fn should_see_the_types_of_its_imports_when_analyzed_alone() {
    let (workspace, _) = load_files(&[
        (
            "/main.src",
            "#import tool from \"tool.src\"\ntype Main\n  x: number\nend type",
        ),
        (
            "/tool.src",
            "#import lib from \"lib.src\"\nf = function(p: Point)\n  return p.x\nend function\ng = function(m: Main)\n  return m.x\nend function",
        ),
        ("/lib.src", POINT),
    ]);

    assert_eq!(
        globals_in(&workspace, "/tool.src", &["f", "g"]),
        ["function(p: Point): number", "function(m: Main): any"]
    );
}

#[test]
fn should_keep_the_types_of_internal_library_modules_inside_the_library() {
    let (workspace, positions) = load_files(&[(
        "/main.src",
        "#import greybel from \"greybel:util\"\nf = function(r: CommitResult)\n  return |r\nend function\ng = function(t: OpenTransaction)\n  return t.count\nend function\nfailures = greybel.Transaction.create.commit.failures",
    )]);

    assert_eq!(hover_texts(&workspace, &positions), ["r: CommitResult"]);
    assert_eq!(
        globals_in(&workspace, "/main.src", &["g", "failures"]),
        ["function(t: OpenTransaction): any", "list<CommandFailure>"]
    );
}

#[test]
fn should_use_named_classes_as_types() {
    let (workspace, positions) = load_files(&[
        (
            "/main.src",
            "#import lib from \"lib.src\"\nf = function(d: Dog)\n  return |d.sound\nend function\nx = lib.Dog.create",
        ),
        (
            "/lib.src",
            "class Dog\n  sound = \"woof\"\nend class\nexport Dog = Dog",
        ),
    ]);

    assert_eq!(
        hover_texts(&workspace, &positions),
        [
            "d: Dog {\n  \"__classID\": string,\n  \"constructor\": function(): Dog,\n  \"create\": function(): Dog,\n  \"classID\": string,\n  \"sound\": string\n}"
        ]
    );
    assert_eq!(
        globals_in(&workspace, "/main.src", &["f", "x"]),
        ["function(d: Dog): string", "Dog"]
    );
}

#[test]
fn should_report_a_type_and_a_class_of_the_same_name() {
    let source = "type Dog = string\nclass Dog\n  sound = \"woof\"\nend class\nf = function(d: Dog)\n  return d\nend function";
    let workspace = with_document(Dialect::Greybel, source);

    assert_eq!(
        declaration_errors(&workspace, "/main.src"),
        [
            (1, "\"Dog\" is also declared at /main.src:2.".to_owned()),
            (2, "\"Dog\" is also declared at /main.src:1.".to_owned()),
        ]
    );
}

#[test]
fn should_prefer_own_declarations_to_imported_ones() {
    let (workspace, _) = load_files(&[
        (
            "/main.src",
            "#import lib from \"lib.src\"\nenum Color\n  Red\nend enum\ntype Size = number\nclass Point\n  y = 1\nend class\nf = function(s: Size, p: Point)\n  return p.y\nend function",
        ),
        (
            "/lib.src",
            "type Point\n  x: number\nend type\n// @typedef {string} Color\n// @vtype Size\nexport g = function(c: Color, p: Point)\n  return p.x\nend function",
        ),
    ]);

    assert_eq!(declaration_errors(&workspace, "/main.src"), []);
    assert_eq!(declaration_errors(&workspace, "/lib.src"), []);
    assert_eq!(
        globals_in(&workspace, "/main.src", &["f"]),
        ["function(s: number, p: Point): number"]
    );
    assert_eq!(
        globals_in(&workspace, "/lib.src", &["g"]),
        ["function(c: string, p: Point): number"]
    );
}

#[test]
fn should_prefer_an_own_class_to_one_of_greybel_scene() {
    let (workspace, positions) = load_files(&[(
        "/main.src",
        "#import scene from \"greybel:scene\"\nclass Camera\n  x = 0\nend class\nclass Level\n  width = 1\nend class\nview = scene.Scene.create(0, 0, 320, 200)\nf = function(c: Camera, l: Level)\n  return c.x + l.width\nend function\nmove = @view.camera.move\nlens = view.cam|era\nown = Camera.cre|ate",
    )]);

    assert_eq!(declaration_errors(&workspace, "/main.src"), []);
    assert_eq!(
        globals_in(&workspace, "/main.src", &["f", "move"]),
        [
            "function(c: Camera, l: Level): number",
            "function(x: number, y: number, zoom: null or number = null): null"
        ]
    );
    assert_eq!(
        hover_types(&workspace, &positions),
        [
            "camera: Camera (greybel:scene)",
            "create: function(): Camera"
        ]
    );
}

#[test]
fn should_prefer_the_classes_of_included_type_files_in_a_project() {
    let (workspace, positions) = load_files(&[
        (
            "/main.src",
            "#import games from \"lib/game.src\"\n#import views from \"render/view.src\"\ngame = games.Game.create(views.View.create)",
        ),
        (
            "/lib/level.src",
            "export class Level\n  width = 100\nend class",
        ),
        (
            "/lib/game.src",
            "#include type \"level.src\"\nexport class Camera\n  x = 0\nend class\nexport class Game\n  camera = null as Camera\n  level = null as Level\n  constructor(view: map)\n    self.camera = Camera.create\n  end function\nend class",
        ),
        (
            "/render/view.src",
            "#import scene from \"greybel:scene\"\n#include type \"../lib/game.src\"\nexport class View\n  view = null as map\n  draw(game: Game): number\n    cam|era = game.camera\n    self.view.camera.move(camera.x, game.level.width)\n    return camera.x\n  end function\nend class",
        ),
    ]);

    for path in [
        "/main.src",
        "/lib/level.src",
        "/lib/game.src",
        "/render/view.src",
    ] {
        assert_eq!(declaration_errors(&workspace, path), [], "{path}");
    }

    assert_eq!(
        hover_types(&workspace, &positions),
        ["camera: Camera (../lib/game.src)"]
    );
}

#[test]
fn should_report_a_name_two_imports_declare_where_a_file_uses_it() {
    let (workspace, _) = load_files(&[
        (
            "/main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"\nf = function(p: Point)\nend function\n// @param {Point} q\ng = function(q)\nend function\nh = function(n: Size)\nend function",
        ),
        (
            "/a.src",
            "export class Point\nend class\ntype Size = number",
        ),
        ("/b.src", "export class Point\nend class\nexport x = 1"),
    ]);

    assert_eq!(
        declaration_errors(&workspace, "/main.src"),
        [
            (
                3,
                "\"Point\" can mean Point (a.src) or Point (b.src).".to_owned()
            ),
            (
                5,
                "\"Point\" can mean Point (a.src) or Point (b.src).".to_owned()
            ),
        ]
    );
    assert_eq!(declaration_errors(&workspace, "/a.src"), []);
    assert_eq!(declaration_errors(&workspace, "/b.src"), []);
}

#[test]
fn should_report_colliding_declarations_of_included_files() {
    let (workspace, _) = load_files(&[
        (
            "/main.src",
            "#include \"a.src\"\n#include \"b.src\"\nclass Size\nend class",
        ),
        ("/a.src", "type Point\n  x: number\nend type"),
        ("/b.src", "type Point = number\n// @typedef {number} Size"),
    ]);

    assert_eq!(
        declaration_errors(&workspace, "/main.src"),
        [(3, "\"Size\" is also declared at /b.src:2.".to_owned())]
    );
    assert_eq!(
        declaration_errors(&workspace, "/a.src"),
        [(1, "\"Point\" is also declared at /b.src:1.".to_owned())]
    );
    assert_eq!(
        declaration_errors(&workspace, "/b.src"),
        [
            (1, "\"Point\" is also declared at /a.src:1.".to_owned()),
            (2, "\"Size\" is also declared at /main.src:3.".to_owned()),
        ]
    );
}

#[test]
fn should_report_declarations_named_like_api_types() {
    let source = "type string = number\nclass shell\nend class\n// @vtype funcRef";
    let workspace = with_document(Dialect::Greybel, source);

    assert_eq!(
        declaration_errors(&workspace, "/main.src"),
        [
            (1, "\"string\" is the name of an API type.".to_owned()),
            (2, "\"shell\" is the name of an API type.".to_owned()),
            (4, "\"funcRef\" is the name of an API type.".to_owned()),
        ]
    );
}

#[test]
fn should_not_report_one_declaration_reached_through_two_imports() {
    let (workspace, _) = load_files(&[
        (
            "/main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"\ntype OpenTransaction = number\n#import greybel from \"greybel:util\"",
        ),
        ("/a.src", "#import lib from \"lib.src\"\nexport x = 1"),
        ("/b.src", "#import lib from \"lib.src\"\nexport y = 1"),
        ("/lib.src", POINT),
    ]);

    assert_eq!(declaration_errors(&workspace, "/main.src"), []);
    assert_eq!(declaration_errors(&workspace, "/lib.src"), []);
}

#[test]
fn should_complete_the_type_names_a_file_sees() {
    let (workspace, positions) = load_files(&[
        (
            "/main.src",
            "#import greybel from \"greybel:util\"\n#import b from \"b.src\"\n// @param {C|} x\nf = function(x)\nend function",
        ),
        (
            "/b.src",
            "class Cat\nend class\n// @param {C|} x\nexport g = function(x)\nend function",
        ),
    ]);
    let labels: Vec<Vec<String>> = positions
        .iter()
        .map(|(path, position)| {
            completion_labels(&workspace, path, *position)
                .into_iter()
                .filter(|label| {
                    ["Cat", "CommitResult", "CommandFailure", "OpenTransaction"]
                        .contains(&label.as_str())
                })
                .collect()
        })
        .collect();

    assert_eq!(
        labels,
        [vec!["Cat", "CommandFailure", "CommitResult"], vec!["Cat"]]
    );
}

#[test]
fn should_hover_a_class_name_in_an_annotation() {
    let (workspace, positions) = load_files(&[(
        "/main.src",
        "class Dog\n  sound = \"woof\"\nend class\nf = function(d: D|og)\nend function",
    )]);

    assert_eq!(
        hover_texts(&workspace, &positions),
        [
            "class Dog {\n  \"__classID\": string,\n  \"constructor\": function(): Dog,\n  \"create\": function(): Dog,\n  \"classID\": string,\n  \"sound\": string\n}"
        ]
    );
    assert!(
        Analyzer::new(&workspace)
            .analysis(&uri("/main.src"))
            .is_some()
    );
}

#[test]
fn should_go_to_the_declaration_of_a_visible_type_name() {
    let (workspace, positions) = load_files(&[
        (
            "/main.src",
            "#import lib from \"lib.src\"\nf = function(p: Poi|nt, q: Mis|sing)\nend function",
        ),
        ("/lib.src", POINT),
    ]);
    let definitions: Vec<Vec<(String, u32, u32)>> = positions
        .iter()
        .map(|(path, position)| {
            Analyzer::new(&workspace)
                .definition(&uri(path), *position)
                .into_iter()
                .map(|location| {
                    (
                        location.uri.path().to_owned(),
                        location.range.start.line,
                        location.range.start.character,
                    )
                })
                .collect()
        })
        .collect();

    assert_eq!(
        definitions,
        [vec![("/lib.src".to_owned(), 1, 6)], Vec::new()]
    );
}

#[test]
fn should_narrow_typeof_tests_to_visible_class_types() {
    let (workspace, _) = load_files(&[
        (
            "/main.src",
            "#import lib from \"lib.src\"\nf = function(x)\n  if typeof(x) == \"Dog\" then return x\n  return null\nend function",
        ),
        (
            "/lib.src",
            "class Dog\n  sound = \"woof\"\nend class\nexport Dog = Dog",
        ),
    ]);

    assert_eq!(
        globals_in(&workspace, "/main.src", &["f"]),
        ["function(x: any): Dog or null"]
    );
}

#[test]
fn should_register_no_type_for_an_anonymous_class() {
    let source = "type Box = number\nBox = class\n  size = 1\nend class\nItem = class\n  name = \"a\"\nend class\nf = function(b: Box, i: Item)\n  return i.name\nend function";
    let workspace = with_document(Dialect::Greybel, source);

    assert_eq!(declaration_errors(&workspace, "/main.src"), []);
    assert_eq!(
        globals_in(&workspace, "/main.src", &["f"]),
        ["function(b: number, i: map): string"]
    );
}

#[test]
fn should_export_the_type_of_an_exported_class() {
    let (workspace, _) = load_files(&[
        (
            "/main.src",
            "#import lib from \"lib.src\"\nf = function(d: Dog)\n  return d.name\nend function",
        ),
        ("/lib.src", "export class Dog\n  name = \"rex\"\nend class"),
    ]);

    assert_eq!(
        globals_in(&workspace, "/main.src", &["f"]),
        ["function(d: Dog): string"]
    );
}

#[test]
fn should_let_an_exported_class_shadow_an_imported_type() {
    let (workspace, positions) = load_files(&[
        (
            "/main.src",
            "#import types from \"types.src\"\nexport class Point\n  y = 1\nend class\nf = function(p: Point)\n  return |p\nend function\no = types.ori|gin",
        ),
        ("/types.src", POINT),
    ]);

    assert_eq!(declaration_errors(&workspace, "/main.src"), []);
    assert_eq!(declaration_errors(&workspace, "/types.src"), []);
    assert_eq!(
        hover_types(&workspace, &positions),
        ["p: Point", "origin: number"]
    );
}

const OTHER_CAMERA: &str = "export class Camera\n  y = 0\nend class";

#[test]
fn should_narrow_typeof_tests_to_every_class_of_the_name() {
    let (workspace, positions) = load_files(&[
        (
            "/main.src",
            "#import other from \"other.src\"\nclass Camera\n  x = 0\nend class\npick = function(a, b)\n  if rnd > 0.5 then return a\n  return b\nend function\nv = pick(Camera.create, other.Camera.create)\nw = pick(v, 1)\nif typeof(w) == \"Camera\" then both = |w\nif typeof(w) != \"Camera\" then rest = |w\nif \"Camera\" == typeof(w) then swapped = |w",
        ),
        ("/other.src", OTHER_CAMERA),
    ]);

    assert_eq!(
        hover_types(&workspace, &positions),
        [
            "w: Camera or Camera (other.src)",
            "w: number",
            "w: Camera or Camera (other.src)"
        ]
    );
}

#[test]
fn should_narrow_switch_typeof_cases_to_every_class_of_the_name() {
    let prelude = "#import other from \"other.src\"\nclass Camera\n  x = 0\nend class\nclass Level\nend class\npick = function(a, b)\n  if rnd > 0.5 then return a\n  return b\nend function\nv = pick(Camera.create, other.Camera.create)\nw = pick(pick(v, Level.create), 1)\n";
    let switch = "switch typeof(w)\n  case \"Camera\"\n    both = |w\n  case \"number\"\n    number = |w\n  else\n    rest = |w\nend switch\nswitch typeof(w)\n  case \"Level\", \"Camera\"\n    maps = |w\nend switch";
    let chain = "if typeof(w) == \"Camera\" then\n  both = |w\nelse if typeof(w) == \"number\" then\n  number = |w\nelse\n  rest = |w\nend if\nif typeof(w) == \"Level\" or typeof(w) == \"Camera\" then\n  maps = |w\nend if";
    let load = |body: &str| {
        load_files(&[
            ("/main.src", &format!("{prelude}{body}")),
            ("/other.src", OTHER_CAMERA),
        ])
    };
    let ((switch, switch_positions), (chain, chain_positions)) = (load(switch), load(chain));
    let warning = "typeof can't tell Camera (main.src) from Camera (other.src).";

    assert_eq!(
        hover_types(&switch, &switch_positions),
        hover_types(&chain, &chain_positions)
    );
    assert_eq!(
        hover_types(&switch, &switch_positions),
        [
            "w: Camera or Camera (other.src)",
            "w: number",
            "w: Level",
            "w: Camera or Camera (other.src) or Level"
        ]
    );
    assert_eq!(
        messages_with_code(&switch, "/main.src", "ambiguous-typeof"),
        [(14, warning.to_owned()), (22, warning.to_owned())]
    );
}

#[test]
fn should_warn_on_a_typeof_test_of_a_name_two_classes_share() {
    let (workspace, _) = load_files(&[
        (
            "/main.src",
            "#import other from \"other.src\"\nclass Camera\n  x = 0\nend class\nclass Level\nend class\nf = function(w)\n  if typeof(w) == \"Camera\" then return 1\n  if typeof(w) == \"Level\" then return 2\n  is_camera = typeof(w) != \"Camera\"\n  switch typeof(w)\n    case \"Camera\"\n      return 3\n  end switch\nend function",
        ),
        ("/other.src", OTHER_CAMERA),
    ]);
    let warning = "typeof can't tell Camera (main.src) from Camera (other.src).";

    assert_eq!(
        messages_with_code(&workspace, "/main.src", "ambiguous-typeof"),
        [
            (8, warning.to_owned()),
            (10, warning.to_owned()),
            (12, warning.to_owned())
        ]
    );
    assert_eq!(
        messages_with_code(&workspace, "/other.src", "ambiguous-typeof"),
        []
    );
}

#[test]
fn should_narrow_typeof_of_class_instances_to_the_class_name() {
    let source = "class Dog\n  name = \"rex\"\nend class\nclass Puppy extends Dog\n  constructor\n    super.constructor\n  end function\nend class\nBox = class\nend class\npick = function(a, b)\n  if rnd > 0.5 then return a\n  return b\nend function\nv = pick(Dog.create, {\"a\": 1})\nif typeof(v) == \"map\" then plain = v\nif typeof(v) != \"map\" then dog = v\nif typeof(v) == \"Dog\" then canine = v\npuppy = Puppy.create\nif typeof(puppy) == \"Dog\" then wrong = puppy\nif typeof(puppy) == \"Puppy\" then right = puppy\nbox = Box.create\nif typeof(box) == \"map\" then anonymous = box\nfresh = new Dog\nif typeof(fresh) == \"map\" then direct = fresh";
    let workspace = with_document(Dialect::Greybel, source);

    assert_eq!(
        globals_in(
            &workspace,
            "/main.src",
            &[
                "v",
                "plain",
                "dog",
                "canine",
                "puppy",
                "wrong",
                "right",
                "anonymous",
                "direct"
            ]
        ),
        [
            "Dog or Puppy or map",
            "map",
            "Dog or Puppy",
            "Dog",
            "Dog or Puppy",
            "Dog",
            "Puppy",
            "map",
            "Dog"
        ]
    );
}

#[test]
fn should_report_unknown_type_names_in_type_comments() {
    let workspace = with_document(
        Dialect::Greybel,
        "// @type Box
// @property {Gone1} a
// @property {Gone2|null} b
// @property {list<Gone3>} c
// @property {Gone1} d
// @function f
//   @param {Gone4} x
//   @returns {Gone5}
Box = {}

// @vtype Row
// @property {Gone6} a
// @vtype Cell
// @property {Row} row
// @extends Gone7

// @type Kid
// @extends map<string, Gone8>
Kid = {}",
    );

    assert_eq!(
        annotation_reports(&workspace, "/main.src"),
        [
            "2:15 Cannot find the type \"Gone1\".",
            "3:15 Cannot find the type \"Gone2\".",
            "4:20 Cannot find the type \"Gone3\".",
            "5:15 Cannot find the type \"Gone1\".",
            "7:14 Cannot find the type \"Gone4\".",
            "8:16 Cannot find the type \"Gone5\".",
            "12:15 Cannot find the type \"Gone6\".",
            "15:13 Cannot find the type \"Gone7\".",
            "18:25 Cannot find the type \"Gone8\".",
        ]
    );
}

#[test]
fn should_report_unknown_type_names_in_type_statements_and_aliases() {
    let workspace = with_document(
        Dialect::Greybel,
        "type Row extends Gone1
  a: Gone2
  // {Gone2} in text
  f(x: list<Gone3>): Gone4
end type
type Rows = list<Gone5>
// @typedef {Gone6|null} Id",
    );

    assert_eq!(
        annotation_reports(&workspace, "/main.src"),
        [
            "1:18 Cannot find the type \"Gone1\".",
            "2:6 Cannot find the type \"Gone2\".",
            "4:13 Cannot find the type \"Gone3\".",
            "4:22 Cannot find the type \"Gone4\".",
            "6:18 Cannot find the type \"Gone5\".",
            "7:14 Cannot find the type \"Gone6\".",
        ]
    );
}

#[test]
fn should_accept_known_type_names_in_declared_types() {
    let workspace = with_document(
        Dialect::Greybel,
        "// @template Item
// @type Box
// @property {Item} first
// @property {T} letter
// @property {Box<Item>} next
// @property {Later|null} later
// @property {file|number|string|null} builtin
// @property {map<string, number>} sizes
// @property {\"on\"|\"off\"} state
// @function f
//   @param {Kind.Sub} x
//   @returns {self}
Box = {}

// @type Pair<Left,Right>
// @property {Left} left
// @property {Right} right
// @extends Kind
Pair = {}

Kind = {}
Kind.Sub = {}

// @typedef {list<Value>} Values<Value>
type Later<Value> extends Kind
  value: Value
end type
type Laters<Value> = list<Later<Value>>",
    );

    assert_eq!(annotation_reports(&workspace, "/main.src"), [] as [&str; 0]);
}

#[test]
fn should_report_an_unknown_name_once_where_a_function_shares_the_comment() {
    let workspace = with_document(
        Dialect::Greybel,
        "// @param {Gone} x
// @vtype Row
// @property {Gone} a
f = function(x)
  return x
end function",
    );

    assert_eq!(
        annotation_reports(&workspace, "/main.src"),
        [
            "1:12 Cannot find the type \"Gone\".",
            "3:15 Cannot find the type \"Gone\".",
        ]
    );
}

#[test]
fn should_check_a_declared_type_in_the_scope_of_its_own_file() {
    let (workspace, _) = load_files(&[
        (
            "/main.src",
            "#import lib from \"lib.src\"\n#import other from \"other.src\"\n// @vtype OnlyMain\n// @property {Row} row\nx = 1",
        ),
        (
            "/other.src",
            "#import lib from \"lib.src\"\nexport y = lib.Box",
        ),
        (
            "/lib.src",
            "#import base from \"base.src\"\n// @type Box\n// @property {Base} base\n// @property {OnlyMain} a\n// @property {Gone} b\nBox = {}\n// @vtype Row\n// @property {Box} box\nexport Box = Box",
        ),
        (
            "/base.src",
            "// @vtype Base\n// @property {number} a\nexport z = 1",
        ),
    ]);

    assert_eq!(
        annotation_reports(&workspace, "/lib.src"),
        [
            "4:15 Cannot find the type \"OnlyMain\".",
            "5:15 Cannot find the type \"Gone\".",
        ]
    );
    assert_eq!(annotation_reports(&workspace, "/main.src"), [] as [&str; 0]);
}

#[test]
fn should_report_an_unknown_name_once_for_all_programs() {
    let files = [
        ("/one.src", "#include \"lib.src\"\nprint 1"),
        ("/two.src", "#include \"lib.src\"\nprint 2"),
        ("/lib.src", "// @vtype Row\n// @property {Gone} a"),
    ];
    let provider: MemoryProvider = files.into_iter().collect();
    let workspace = load(Dialect::Greybel, &provider, &["/one.src", "/two.src"]);

    assert_eq!(
        annotation_reports(&workspace, "/lib.src"),
        ["2:15 Cannot find the type \"Gone\"."]
    );
}
