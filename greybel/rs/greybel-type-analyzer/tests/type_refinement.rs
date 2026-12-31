use greybel_type_analyzer::{Analyzer, DiagnosticKind, Dialect};

use crate::support::diagnostics::{messages_of_kind, to_owned_messages};
use crate::support::type_refinement::{
    ITEM, NULLABLE, SHELL, THREE, branches, compare_switch_and_if_branches, function_locals,
};
use crate::support::{
    PATH, globals, greyscript_globals, locals, miniscript_globals, parse_markers, uri,
    with_document,
};

#[test]
fn should_narrow_both_branches_by_isa_and_typeof() {
    let (two, three) = (ITEM, THREE);

    let isa = branches(two, "item isa string");
    let typeof_left = branches(two, "typeof(item) == \"string\"");
    let typeof_right = branches(two, "\"string\" == typeof(item)");
    let typeof_not_equal = branches(two, "typeof(item) != \"string\"");
    let not_isa = branches(two, "not item isa string");
    let isa_map = branches(three, "item isa map");

    assert_eq!(isa, ["string", "number"]);
    assert_eq!(typeof_left, ["string", "number"]);
    assert_eq!(typeof_right, ["string", "number"]);
    assert_eq!(typeof_not_equal, ["number", "string"]);
    assert_eq!(not_isa, ["number", "string"]);
    assert_eq!(isa_map, ["map", "number or string"]);
}

#[test]
fn should_narrow_by_isa_against_a_map_of_the_script() {
    let source = "A = {\"a\": 1}
        B = {\"b\": \"x\"}
        item = new A
        if rnd then item = new B
        if rnd then item = 1
        if item isa A then
          positive = item.a
        else
          negative = item
        end if
        other = {}
        if other isa A then instance = other.a";

    let types = miniscript_globals(source, &["positive", "negative", "instance"]);

    assert_eq!(types, ["number", "map or number", "number"]);
}

#[test]
fn should_narrow_by_null_checks() {
    let prelude = "item = null\nif rnd then item = \"hello\"\n";

    let equal = branches(prelude, "item == null");
    let not_equal = branches(prelude, "null != item");

    assert_eq!(equal, ["null", "string"]);
    assert_eq!(not_equal, ["string", "null"]);
}

#[test]
fn should_combine_conjunctions_and_disjunctions() {
    let contradiction = "item = {}\nitem = \"hello\"\nif item isa map and typeof(item) == \"string\" then\n  output = item\nend if";

    let conjunction = branches(ITEM, "item isa string and typeof(item) == \"string\"");
    let negated_condition = branches(ITEM, "not (item isa string and typeof(item) == \"string\")");
    let disjunction = branches(
        THREE,
        "typeof(item) == \"string\" or typeof(item) == \"number\"",
    );
    let contradiction = miniscript_globals(contradiction, &["output"]);

    assert_eq!(conjunction, ["string", "number"]);
    assert_eq!(negated_condition, ["number", "string"]);
    assert_eq!(disjunction, ["number or string", "map"]);
    assert_eq!(contradiction, ["unknown"]);
}

#[test]
fn should_carry_earlier_negations_through_else_if_chains() {
    let source = format!(
        "{THREE}if item isa string then\n  a = item\nelse if item isa number then\n  b = item\nelse\n  c = item\nend if\nif item isa string then\n  d = item\nelse\n  if item isa number then\n    e = item\n  else\n    f = item\n  end if\nend if"
    );

    let types = miniscript_globals(&source, &["a", "b", "c", "d", "e", "f"]);

    assert_eq!(
        types,
        ["string", "number", "map", "string", "number", "map"]
    );
}

#[test]
fn should_retain_outer_facts_in_nested_conditions() {
    let source = "source = 1
        if rnd then source = \"oops\"
        label = 1
        if rnd then label = \"ok\"
        if source isa number then
          if source isa number and label isa string then
            positive = label
          else
            negative = label
          end if
        end if";

    let types = miniscript_globals(source, &["positive", "negative"]);

    assert_eq!(types, ["string", "number"]);
}

#[test]
fn should_end_the_narrowing_on_assignment() {
    let source = format!(
        "{ITEM}if item isa string then\n  before = item\n  item = 123\n  after = item\nend if"
    );

    let types = miniscript_globals(&source, &["before", "after"]);

    assert_eq!(types, ["string", "number"]);
}

#[test]
fn should_write_properties_onto_the_narrowed_maps() {
    let source = format!("{THREE}if item isa map then\n  item.foo = 1\nend if\nresult = item.foo");

    let types = miniscript_globals(&source, &["result"]);

    assert_eq!(types, ["number"]);
}

#[test]
fn should_give_unknown_values_the_tested_kind() {
    let source = "item = get_custom_object.value\nif typeof(item) == \"string\" then\n  output = item\nend if";

    let types = greyscript_globals(source, &["output"]);

    assert_eq!(types, ["string"]);
}

#[test]
fn should_keep_the_others_narrowed_by_a_guard_on_another_variable() {
    let prelude = format!("{ITEM}guard = 1\n");

    let not_isa = branches(&prelude, "guard isa number and not item isa string");
    let typeof_not_equal = branches(&prelude, "guard isa number and typeof(item) != \"string\"");

    assert_eq!(not_isa, ["number", "string"]);
    assert_eq!(typeof_not_equal, ["number", "string"]);
}

#[test]
fn should_narrow_by_typeof_what_nothing_assigned() {
    let source = "item = get_custom_object.item
            if typeof(item) == \"string\" then
              output = item
            end if";

    let types = greyscript_globals(source, &["output"]);

    assert_eq!(types, ["string"]);
}

#[test]
fn should_land_entries_written_in_a_branch_on_the_map() {
    let source = "item = {}
            if rnd then item = \"hello\"
            if typeof(item) == \"string\" then
              positive = item
            else
              item.value = 123
            end if
            output = item.value";

    let types = greyscript_globals(source, &["item", "output"]);

    assert_eq!(types, ["map or string", "number"]);
}

#[test]
fn should_narrow_else_if_conditions_by_the_earlier_conditions() {
    let (source, positions) = parse_markers(&format!(
        "{THREE}if item isa map then\n  print 1\nelse if |item isa string then\n  print 2\nend if"
    ));
    let workspace = with_document(Dialect::MiniScript, &source);

    let hover = Analyzer::new(&workspace)
        .hover(&uri(PATH), positions[0])
        .map(|hover| hover.text);

    assert_eq!(hover.as_deref(), Some("item: number or string"));
}

#[test]
fn should_not_narrow_outer_variables_in_a_function_defined_in_a_branch() {
    let source = format!(
        "{ITEM}if item isa string then\n  read = function\n    inner = item\n  end function\nend if"
    );
    let workspace = with_document(Dialect::MiniScript, &source);
    let analysis = Analyzer::new(&workspace)
        .analysis(&uri(PATH))
        .expect("the document is loaded");

    let types = locals(analysis, 0, &["inner"]);

    assert_eq!(types, ["number or string"]);
}

#[test]
fn should_narrow_by_truthiness() {
    let truthy = branches(NULLABLE, "item");
    let falsy = branches(NULLABLE, "not item");
    let exits = greyscript_globals(
        &format!("{NULLABLE}if not item then exit(\"none\")\noutput = item"),
        &["output"],
    );

    assert_eq!(truthy, ["string", "null or string"]);
    assert_eq!(falsy, ["null or string", "string"]);
    assert_eq!(exits, ["string"]);
}

#[test]
fn should_narrow_the_right_side_of_and_and_or() {
    let hover = |condition: &str| {
        let (source, positions) = parse_markers(&format!("{NULLABLE}x = {condition}"));
        let workspace = with_document(Dialect::MiniScript, &source);

        Analyzer::new(&workspace)
            .hover(&uri(PATH), positions[0])
            .map(|hover| hover.text)
    };

    assert_eq!(
        hover("item != null and |item.len").as_deref(),
        Some("item: string")
    );
    assert_eq!(
        hover("item == null or |item.len").as_deref(),
        Some("item: string")
    );
    assert_eq!(hover("item and |item.len").as_deref(), Some("item: string"));
}

#[test]
fn should_narrow_members_by_null_checks_truthiness_and_isa() {
    let source = format!(
        "{SHELL}if m.shell != null then positive = m.shell
        if m.shell then truthy = m.shell
        if m[\"shell\"] isa string then indexed = m.shell
        if not m.shell then exit(\"none\")
        after = m.shell"
    );

    let types = greyscript_globals(&source, &["positive", "truthy", "indexed", "after"]);

    assert_eq!(types, ["string", "string", "string", "string"]);
}

#[test]
fn should_narrow_members_of_self() {
    let source = "Session = {\"shell\": null}
        Session.connect = function
          self.shell = \"x\"
        end function
        Session.run = function
          if self.shell == null then return
          output = self.shell
        end function";

    let types = function_locals(source, 1, &["output"]);

    assert_eq!(types, ["string"]);
}

#[test]
fn should_read_a_member_as_its_last_assignment() {
    let source = "m = {}
        m.v = \"a\"
        if rnd then m.v = 1
        m.v = [1]
        assigned = m.v
        m[\"v\"] = \"b\"
        indexed = m.v";

    let types = greyscript_globals(source, &["assigned", "indexed"]);

    assert_eq!(types, ["list<number>", "string"]);
}

#[test]
fn should_drop_member_facts_at_assignments_and_calls_that_change_the_member() {
    let alias = greyscript_globals(
        &format!(
            "{SHELL}if m.shell != null then\n  other = m\n  other.shell = null\n  after = m.shell\nend if"
        ),
        &["after"],
    );
    let base = greyscript_globals(
        &format!("{SHELL}n = m\nif m.shell != null then\n  m = n\n  after = m.shell\nend if"),
        &["after"],
    );
    let function = greyscript_globals(
        &format!(
            "{SHELL}reset = function\n  m.shell = null\nend function\nif m.shell != null then\n  reset\n  after = m.shell\nend if"
        ),
        &["after"],
    );
    let computed_key = greyscript_globals(
        &format!(
            "{SHELL}k = \"shell\"\nif m.shell != null then\n  m[k] = null\n  after = m.shell\nend if"
        ),
        &["after"],
    );
    let unknown = function_locals(
        &format!(
            "{SHELL}run = function(callback)\n  if m.shell != null then\n    callback(1)\n    after = m.shell\n  end if\nend function"
        ),
        0,
        &["after"],
    );
    let list = greyscript_globals(
        &format!("{SHELL}l = [1]\nif m.shell != null then\n  l[0] = 2\n  after = m.shell\nend if"),
        &["after"],
    );

    assert_eq!(alias, ["null or string"]);
    assert_eq!(base, ["null or string"]);
    assert_eq!(function, ["null or string"]);
    assert_eq!(computed_key, ["null or string"]);
    assert_eq!(unknown, ["null or string"]);
    assert_eq!(list, ["string"]);
}

#[test]
fn should_widen_a_member_fact_by_mutations() {
    let member = greyscript_globals(
        "m = {}\nm.items = []\nm.items.push(1)\noutput = m.items",
        &["output"],
    );
    let variable = greyscript_globals("items = []\nitems.push(1)\noutput = items", &["output"]);

    assert_eq!(member, variable);
}

#[test]
fn should_narrow_to_the_class_named_by_typeof() {
    let source = "anyObj = get_custom_object.value
        if typeof(anyObj) == \"shell\" then shell = anyObj
        if typeof(anyObj) == \"computer\" then computer = anyObj
        if typeof(anyObj) == \"file\" then file = anyObj
        known = get_shell
        if rnd then known = get_shell.host_computer
        if typeof(known) == \"computer\" then picked = known
        if typeof(known) != \"computer\" then other = known";

    let types = greyscript_globals(
        source,
        &["shell", "computer", "file", "known", "picked", "other"],
    );

    assert_eq!(types[..3], ["shell", "computer", "file"]);
    assert_eq!(types[4], "computer");
    assert!(types[3].contains("computer"), "{types:?}");
    assert!(!types[5].contains("computer"), "{types:?}");
}

#[test]
fn should_narrow_to_the_custom_type_named_by_typeof() {
    let source = r#"// @type HelloWorld
        // @property {number} greeting
        HelloWorld = {}
        HelloWorld.classID = "HelloWorld"

        item = get_custom_object.value
        if typeof(item) == "HelloWorld" then hello = item
        maybe = new HelloWorld
        if rnd then maybe = 1
        if typeof(maybe) == "HelloWorld" then picked = maybe
        if typeof(maybe) != "HelloWorld" then other = maybe"#;

    let types = greyscript_globals(source, &["hello", "picked", "other"]);

    assert_eq!(types[0], "HelloWorld");
    assert_eq!(types[2], "number");
    assert!(!types[1].contains("number"), "{types:?}");
}

#[test]
fn should_narrow_an_untyped_parameter_by_typeof_in_each_branch() {
    let source = "getRoot = function(anyObj)
          if typeof(anyObj) == \"shell\" then root = anyObj.host_computer.File(\"/\")
          if typeof(anyObj) == \"computer\" then folder = anyObj.File(\"/\")
          if typeof(anyObj) == \"file\" then file = anyObj
        end function";

    let types = function_locals(source, 0, &["root", "folder", "file"]);

    assert_eq!(
        types,
        ["file or null or string", "file or null or string", "file"]
    );
}

#[test]
fn should_find_a_map_key_inside_a_has_index_guard() {
    let source = "info = {\"name\": \"a\"}
        mo = {}
        if info.hasIndex(\"scale\") then mo.scale = info.scale
        if info.hasIndex(\"scale\") then mo.scale = info[\"scale\"]
        if hasIndex(info, \"scale\") then mo.scale = info.scale";
    let workspace = with_document(Dialect::GreyScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(messages, to_owned_messages(&[]));
}

#[test]
fn should_find_map_keys_for_has_index_conjunctions() {
    let source = "info = {\"name\": \"a\"}
        mo = {}
        if info.hasIndex(\"scale\") and info.hasIndex(\"size\") then mo.size = info.size + info.scale
        if rnd and info.hasIndex(\"scale\") then mo.scale = info.scale
        if info.hasIndex(\"scale\") or rnd then mo.scale = info.scale";
    let workspace = with_document(Dialect::GreyScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(
        messages,
        to_owned_messages(&[(5, "Cannot find \"scale\" in this map.")])
    );
}

#[test]
fn should_report_a_map_key_after_a_has_index_guard() {
    let source = "info = {\"name\": \"a\"}
        mo = {}
        if info.hasIndex(\"scale\") then mo.scale = info.scale
        mo.scale = info.scale";
    let workspace = with_document(Dialect::GreyScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(
        messages,
        to_owned_messages(&[(4, "Cannot find \"scale\" in this map.")])
    );
}

#[test]
fn should_report_a_map_key_in_the_else_branch_of_a_has_index_guard() {
    let source = "info = {\"name\": \"a\"}
        mo = {}
        if info.hasIndex(\"scale\") then
          mo.scale = 1
        else
          mo.scale = info.scale
        end if";
    let workspace = with_document(Dialect::GreyScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(
        messages,
        to_owned_messages(&[(6, "Cannot find \"scale\" in this map.")])
    );
}

#[test]
fn should_narrow_switch_typeof_cases_like_an_if_chain() {
    let source = "item = get_shell
        if rnd then item = get_shell.host_computer
        if rnd then item = {\"a\": 1}
        if rnd then item = \"s\"
        if rnd then item = 1
        {}";

    let (switch, chain) = compare_switch_and_if_branches(
        source,
        "typeof(item)",
        "item",
        &[
            &["\"shell\""],
            &["\"computer\"", "\"map\""],
            &["\"string\""],
        ],
    );

    assert_eq!(switch, chain);
    assert_eq!(
        chain,
        ["shell", "computer or map", "string", "null or number"]
    );
}

#[test]
fn should_narrow_switch_literal_cases_like_an_if_chain() {
    let source = "f = function(p: \"tcp\"|\"udp\"|\"icmp\"|null)
          {}
        end function";

    let (switch, chain) =
        compare_switch_and_if_branches(source, "p", "p", &[&["null"], &["\"tcp\"", "\"udp\""]]);

    assert_eq!(switch, chain);
    assert_eq!(chain, ["null", "\"tcp\" or \"udp\"", "\"icmp\""]);
}

#[test]
fn should_narrow_the_access_path_of_a_switch_subject() {
    let source = "m = {\"kind\": null}
        if rnd then m.kind = \"s\"
        if rnd then m.kind = 1
        {}";

    let member = compare_switch_and_if_branches(source, "m.kind", "m.kind", &[&["null"], &["1"]]);
    let index =
        compare_switch_and_if_branches(source, "@m[\"kind\"]", "m[\"kind\"]", &[&["null"], &["1"]]);
    let typeof_member = compare_switch_and_if_branches(
        source,
        "typeof(m.kind)",
        "m.kind",
        &[&["\"string\""], &["\"null\""]],
    );

    assert_eq!(member.0, member.1);
    assert_eq!(member.1, ["null", "number", "number or string"]);
    assert_eq!(index.0, index.1);
    assert_eq!(index.1, ["null", "number", "number or string"]);
    assert_eq!(typeof_member.0, typeof_member.1);
    assert_eq!(typeof_member.1, ["string", "null", "number"]);
}

#[test]
fn should_narrow_type_cases_of_a_switch_on_an_access_path() {
    let source = "m = {\"kind\": null}
        if rnd then m.kind = \"s\"
        if rnd then m.kind = [1]
        switch m.kind
          case is string | list
            globals.a = m.kind
          else
            globals.b = m.kind
        end switch";

    let types = globals(Dialect::Greybel, source, &["a", "b"]);

    assert_eq!(types, ["list<number> or string", "null"]);
}

#[test]
fn should_narrow_nothing_by_a_switch_on_a_call() {
    let source = format!("{ITEM}same = function(v)\n  return v\nend function\n{{}}");

    let call = compare_switch_and_if_branches(&source, "same(item)", "item", &[&["\"hello\""]]);
    let typeof_call =
        compare_switch_and_if_branches(&source, "typeof(same(item))", "item", &[&["\"string\""]]);

    assert_eq!(call.0, call.1);
    assert_eq!(call.1, ["number or string", "number or string"]);
    assert_eq!(typeof_call.0, typeof_call.1);
    assert_eq!(typeof_call.1, ["number or string", "number or string"]);
}

#[test]
fn should_narrow_after_a_switch_whose_cases_return() {
    let source = "f = function(item: number|string|list)
          switch typeof(item)
            case \"string\"
              return 1
            case \"number\"
              globals.number = item
              return 2
          end switch
          globals.rest = item
        end function";

    let types = globals(Dialect::Greybel, source, &["number", "rest"]);

    assert_eq!(types, ["number", "list<any>"]);
}

const CLASSES: &str = "class Camera
          x = 0
        end class
        class Level
        end class
        pick = function(a, b)
          if rnd > 0.5 then return a
          return b
        end function
        w = pick(pick(Camera.create, Level.create), 1)
        {}";

#[test]
fn should_narrow_typeof_cases_of_classes_and_basic_types_like_an_if_chain() {
    let cases = |cases: &[&[&str]]| {
        let (switch, chain) = compare_switch_and_if_branches(CLASSES, "typeof(w)", "w", cases);

        assert_eq!(switch, chain);

        chain
    };

    assert_eq!(
        cases(&[&["\"Camera\""], &["\"Level\"", "\"number\""]]),
        ["Camera", "Level or number", "unknown"]
    );
    assert_eq!(cases(&[&["\"number\""]]), ["number", "Camera or Level"]);
    assert_eq!(
        cases(&[&["\"Level\"", "\"number\""]]),
        ["Level or number", "Camera"]
    );
    assert_eq!(
        cases(&[&["\"number\"", "\"Camera\""], &["\"Level\""]]),
        ["Camera or number", "Level", "unknown"]
    );
}

#[test]
fn should_combine_negated_typeof_tests_of_classes_and_basic_types() {
    let source = CLASSES.replace(
        "{}",
        "if typeof(w) != \"Camera\" and typeof(w) != \"number\" then
          a = w
        else
          b = w
        end if
        if not (typeof(w) == \"Level\" or typeof(w) == \"number\") then c = w
        if typeof(w) == \"Camera\" or typeof(w) == \"Level\" then
          if typeof(w) != \"Level\" then
            d = w
          else
            e = w
          end if
        end if
        if typeof(w) != \"Camera\" then
          if typeof(w) != \"Level\" then f = w
        end if
        if typeof(w) == \"Camera\" and typeof(w) == \"Level\" then g = w",
    );

    let types = globals(
        Dialect::Greybel,
        &source,
        &["a", "b", "c", "d", "e", "f", "g"],
    );

    assert_eq!(
        types,
        [
            "Level",
            "Camera or number",
            "Camera",
            "Camera",
            "Level",
            "number",
            "unknown"
        ]
    );
}

#[test]
fn should_keep_maps_when_typeof_is_not_a_name_nothing_has() {
    let source =
        "m = {}\nif rnd then m = 1\nif typeof(m) != \"Foo\" then\n  a = m\nelse\n  b = m\nend if";

    let types = miniscript_globals(source, &["a", "b"]);

    assert_eq!(types, ["map or number", "map"]);
}

/// API type names and classIDs from the game's `GreyObject` classes.
const API_CLASS_IDS: [(&str, &str); 29] = [
    ("shell", "shell"),
    ("computer", "computer"),
    ("file", "file"),
    ("port", "port"),
    ("router", "router"),
    ("admin", "admin"),
    ("adminNetwork", "adminNetwork"),
    ("adminComputer", "adminComputer"),
    ("ftpShell", "ftpshell"),
    ("ftpComputer", "ftpComputer"),
    ("ftpFile", "ftpFile"),
    ("metaxploit", "MetaxploitLib"),
    ("metaLib", "MetaLib"),
    ("netSession", "NetSession"),
    ("crypto", "cryptoLib"),
    ("aptClient", "aptclientLib"),
    ("blockchain", "blockchainLib"),
    ("wallet", "wallet"),
    ("coin", "coin"),
    ("subWallet", "subwallet"),
    ("metaMail", "MetaMail"),
    ("service", "service"),
    ("ctfEvent", "ctfEvent"),
    ("smartAppliance", "SmartAppliance"),
    ("trafficNet", "TrafficNet"),
    ("debugLibrary", "debugLibrary"),
    ("window", "window"),
    ("container", "container"),
    ("widget", "widget"),
];

#[test]
fn should_narrow_typeof_of_each_api_class_name_typeof_returns() {
    let names: Vec<String> = (0..API_CLASS_IDS.len())
        .map(|index| format!("v{index}"))
        .collect();
    let tests: Vec<String> = API_CLASS_IDS
        .iter()
        .enumerate()
        .map(|(index, (_, class_id))| format!("if typeof(x) == \"{class_id}\" then v{index} = x"))
        .collect();
    let source = format!("x = get_custom_object.value\n{}", tests.join("\n"));

    let types = greyscript_globals(
        &source,
        &names.iter().map(String::as_str).collect::<Vec<_>>(),
    );

    assert_eq!(types, API_CLASS_IDS.map(|(type_name, _)| type_name));
}

const API_OBJECTS: &str = "// @return {shell|computer|metaxploit|number}
pick = function
end function
x = pick
{}";

#[test]
fn should_not_narrow_typeof_of_an_api_type_name_typeof_never_returns() {
    let source = API_OBJECTS.replace(
        "{}",
        "if typeof(x) == \"metaxploit\" then
  a = x
else
  b = x
end if
y = get_custom_object.value
if typeof(y) == \"metaxploit\" then c = y",
    );

    let types = globals(Dialect::GreyScript, &source, &["a", "b", "c"]);

    assert_eq!(
        types,
        [
            "computer or metaxploit or number or shell",
            "computer or metaxploit or number or shell",
            "any"
        ]
    );
}

#[test]
fn should_combine_typeof_tests_of_api_classes_and_basic_types() {
    let source = API_OBJECTS.replace(
        "{}",
        "if typeof(x) == \"shell\" or typeof(x) == \"number\" then
  a = x
else
  b = x
end if
if typeof(x) != \"MetaxploitLib\" and typeof(x) != \"computer\" then c = x
if typeof(x) == \"map\" then d = x
if typeof(x) != \"map\" then e = x",
    );

    let types = globals(Dialect::GreyScript, &source, &["a", "b", "c", "d", "e"]);

    assert_eq!(
        types,
        [
            "number or shell",
            "computer or metaxploit",
            "number or shell",
            "unknown",
            "computer or metaxploit or number or shell"
        ]
    );
}

#[test]
fn should_narrow_typeof_cases_of_api_classes_like_an_if_chain() {
    let cases = |cases: &[&[&str]]| {
        let (switch, chain) = compare_switch_and_if_branches(API_OBJECTS, "typeof(x)", "x", cases);

        assert_eq!(switch, chain);

        chain
    };

    assert_eq!(
        cases(&[&["\"shell\""], &["\"MetaxploitLib\"", "\"number\""]]),
        ["shell", "metaxploit or number", "computer"]
    );
    assert_eq!(
        cases(&[&["\"metaxploit\""]]),
        [
            "computer or metaxploit or number or shell",
            "computer or metaxploit or number or shell"
        ]
    );
}

#[test]
fn should_warn_on_a_typeof_test_of_an_api_type_name_typeof_never_returns() {
    let source = "x = get_custom_object.value
if typeof(x) == \"metaxploit\" then print(1)
if \"ftpShell\" != typeof(x) then print(2)
if typeof(x) == \"MetaxploitLib\" or typeof(x) == \"shell\" then print(3)
switch typeof(x)
  case \"netSession\", \"NetSession\"
    print(4)
end switch";
    let workspace = with_document(Dialect::Greybel, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::ImpossibleTypeof);

    assert_eq!(
        messages,
        to_owned_messages(&[
            (
                2,
                "typeof returns \"MetaxploitLib\" for metaxploit objects, not \"metaxploit\"."
            ),
            (
                3,
                "typeof returns \"ftpshell\" for ftpShell objects, not \"ftpShell\"."
            ),
            (
                6,
                "typeof returns \"NetSession\" for netSession objects, not \"netSession\"."
            )
        ])
    );
}

#[test]
fn should_keep_payload_maps_by_the_class_id_of_partial_objects() {
    let source = "// @return {debugLibrary}
debug = function
end function
result = debug.payload(\"0x7A69F4C3\", \"/lib/init.so\")
if typeof(result) == \"list\" then
  o = result[0]
  if typeof(o) == \"pcomputer\" then
    a = o
  else if typeof(o) == \"pfile\" then
    b = o
  else
    c = o
  end if
end if";

    let types = greyscript_globals(source, &["a", "b", "c"]);

    assert_eq!(types, ["map<any,any>", "map<any,any>", "map<any,any>"]);
}

#[test]
fn should_keep_maps_in_both_branches_of_a_class_id_nothing_has() {
    let source = "class Dog
end class
m = {\"name\": \"x\"}
if rnd then m = 1
if typeof(m) == \"Thing\" then
  a = m
else
  b = m
end if
x = m
if rnd then x = Dog.create
if rnd then x = get_shell
if typeof(x) == \"Thing\" then c = x
if typeof(x) == \"Dog\" then d = x
if typeof(x) == \"shell\" then e = x
if typeof(x) == \"map\" then f = x
if typeof(x) != \"map\" then g = x";

    let types = globals(
        Dialect::Greybel,
        source,
        &["a", "b", "c", "d", "e", "f", "g"],
    );

    assert_eq!(
        types,
        [
            "map",
            "map or number",
            "map",
            "Dog",
            "shell",
            "map",
            "Dog or null or number or shell or string"
        ]
    );
}

#[test]
fn should_keep_maps_in_typeof_cases_of_a_class_id_nothing_has_like_an_if_chain() {
    let source = "pick = function(a, b)
  if rnd > 0.5 then return a
  return b
end function
w = pick(pick({\"a\": 1}, 1), get_shell)
{}";
    let cases = |cases: &[&[&str]]| {
        let (switch, chain) = compare_switch_and_if_branches(source, "typeof(w)", "w", cases);

        assert_eq!(switch, chain);

        chain
    };

    assert_eq!(
        cases(&[&["\"pcomputer\""], &["\"pfile\"", "\"number\""]]),
        ["map", "map or number", "map or null or shell or string"]
    );
}
