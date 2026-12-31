use greybel_type_analyzer::{Analyzer, DiagnosticKind, Dialect};

use crate::support::diagnostics::messages_of_kind;
use crate::support::{
    PATH, greyscript_globals, miniscript_globals, parse_markers, uri, with_document,
};

#[test]
fn should_widen_a_list_on_push() {
    let source = "items = []
        items.push(1)
        items.insert(0, \"a\")
        first = items[0]
        again = items.push(2)
        popped = items.pop
        values = items.values
        empty = []
        nothing = empty.pop";

    let types = miniscript_globals(
        source,
        &[
            "items", "first", "again", "popped", "values", "empty", "nothing",
        ],
    );

    assert_eq!(
        types,
        [
            "list<number or string>",
            "number or string",
            "list<number or string>",
            "null or number or string",
            "list<number or string>",
            "list<unknown>",
            "null"
        ]
    );
}

#[test]
fn should_widen_a_list_on_index_assignment() {
    let source = "xs = []\nxs[0] = \"a\"\nys = [1]\nys[ys.len - 1] = \"b\"";

    let types = miniscript_globals(source, &["xs", "ys"]);

    assert_eq!(types, ["list<string>", "list<number or string>"]);
}

#[test]
fn should_widen_members_and_self() {
    let source = "o = {\"items\": []}
        o.items.push(1)
        n = o.items
        Bag = {\"all\": []}
        Bag.add = function(value)
          self.all.push(value)
        end function
        Bag.add(\"x\")
        all = Bag.all";

    let types = miniscript_globals(source, &["n", "all"]);

    assert_eq!(types, ["list<number>", "list<any>"]);
}

#[test]
fn should_add_keys_when_pushing_onto_a_map() {
    let source = "seen = {}
        seen.push(\"a\")
        keys = seen.indexes
        values = seen.values
        key = seen.pop
        same = seen.push(\"b\")";

    let types = greyscript_globals(source, &["keys", "values", "key", "same"]);

    assert_eq!(
        types,
        ["list<string>", "list<number>", "null or string", "map"]
    );
}

#[test]
fn should_not_widen_aliases() {
    let source = "a = []\nb = a\nb.push(1)";

    let types = miniscript_globals(source, &["a", "b"]);

    assert_eq!(types, ["list<unknown>", "list<number>"]);
}

#[test]
fn should_widen_the_argument_a_mutates_tag_names() {
    let source = "// @param {list<T>} out
        // @param {T} item
        // @mutates out
        add = function(out, item)
          out.push(item)
        end function
        names = []
        add(names, \"x\")
        add(names, 1)";

    let types = miniscript_globals(source, &["names"]);

    assert_eq!(types, ["list<number or string>"]);
}

#[test]
fn should_widen_a_generic_custom_type_by_mutates() {
    let source = "// @vtype Stack<T>
        // @function push
        //   @param {T} item
        //   @returns {self}
        //   @mutates
        // @function pop
        //   @returns {T}

        // @define {Stack<string>}
        stack = {}
        again = stack.push(1)
        top = stack.pop";

    let types = miniscript_globals(source, &["stack", "again", "top"]);

    assert_eq!(
        types,
        [
            "Stack<number or string>",
            "Stack<number or string>",
            "number or string"
        ]
    );
}

#[test]
fn should_report_a_mutates_tag_naming_no_parameter() {
    let source = "// @param {list<T>} out
        // @mutates items
        f = function(out)
        end function";
    let workspace = with_document(Dialect::MiniScript, source);

    let messages: Vec<String> = Analyzer::new(&workspace)
        .analysis(&uri(PATH))
        .expect("added")
        .diagnostics(0)
        .iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::InvalidAnnotation)
        .map(|diagnostic| diagnostic.message.clone())
        .collect();

    assert_eq!(messages, ["@mutates \"items\" names no @param."]);
}

#[test]
fn should_widen_an_entry_reached_by_index_on_push() {
    let source = "m = {\"k\": []}\nm[\"k\"].push(1)\nf = function\n  m[\"k\"].push(\"a\")\nend function\nf\nx = m[\"k\"]";

    let types = miniscript_globals(source, &["x"]);

    assert_eq!(types, ["list<number or string>"]);
}

#[test]
fn should_widen_an_argument_a_function_adds_to() {
    let source = "fill = function(l)
          l.push(1)
        end function
        passOn = function(l)
          fill(l)
        end function
        replace = function(l)
          l = []
          l.push(\"x\")
        end function
        put = function(d, k)
          d[k] = true
        end function
        filled = []
        fill(filled)
        passed = []
        passOn(passed)
        replaced = []
        replace(replaced)
        m = {}
        put(m, \"a\")
        keys = m.indexes";

    let types = miniscript_globals(source, &["filled", "passed", "replaced", "keys"]);

    assert_eq!(
        types,
        [
            "list<number>",
            "list<number>",
            "list<unknown>",
            "list<string>"
        ]
    );
}

#[test]
fn should_type_self_in_functions_stored_on_a_value_type() {
    let (source, positions) = parse_markers(
        "list.append = function(v)\n  |self.push(v)\nend function\nstring.shout = function\n  return |self.upper\nend function\nitems = []\nitems.append(3)\n|items",
    );
    let workspace = with_document(Dialect::MiniScript, &source);
    let hover = |position| {
        Analyzer::new(&workspace)
            .hover(&uri(PATH), position)
            .map(|hover| hover.text)
    };

    let texts: Vec<Option<String>> = positions.into_iter().map(hover).collect();

    assert_eq!(
        texts,
        [
            Some("self: list<any>".to_owned()),
            Some("self: string".to_owned()),
            Some("items: list<number>".to_owned()),
        ]
    );
}

#[test]
fn should_widen_an_outer_list_a_called_function_pushes_onto() {
    let source = "queue = []
        add = function(x)
          queue.push(x)
        end function
        add([1, 2])
        item = queue.pop
        print(item[0])";

    assert_eq!(
        messages_of_kind(
            &with_document(Dialect::MiniScript, source),
            DiagnosticKind::IndexOfNonIndexable
        ),
        []
    );
}

#[test]
fn should_widen_outer_containers_a_called_function_mutates() {
    let source = "insertions = []
        insert = function
          insertions.insert(0, 1)
        end function
        insert
        first = insertions.pop
        assignments = []
        assign = function(value)
          assignments[0] = value
        end function
        assign(\"a\")
        second = assignments.pop
        entries = {}
        see = function
          entries.push(\"a\")
        end function
        see
        key = entries.pop
        nested = []
        fill = function
          nested.push(1)
        end function
        wrap = function
          fill
        end function
        wrap
        third = nested.pop";

    let types = miniscript_globals(source, &["first", "second", "key", "third"]);

    assert_eq!(
        types,
        ["null or number", "any", "null or string", "null or number"]
    );
}

#[test]
fn should_keep_an_outer_list_empty_while_a_function_that_pushes_onto_it_is_not_called() {
    let source = "queue = []
        add = function
          queue.push([1])
        end function
        item = queue.pop
        print(item[0])";

    let types = miniscript_globals(source, &["queue", "item"]);

    assert_eq!(types, ["list<list<number>>", "null"]);
    assert_eq!(
        messages_of_kind(
            &with_document(Dialect::MiniScript, source),
            DiagnosticKind::IndexOfNonIndexable
        ),
        [(6, "Cannot index a value of type null.".to_owned())]
    );
}

#[test]
fn should_keep_an_outer_list_empty_before_a_function_that_pushes_onto_it_runs() {
    let source = "queue = []
        add = function
          queue.push([1])
        end function
        before = queue.pop
        print(before[0])
        add
        after = queue.pop";

    let types = miniscript_globals(source, &["queue", "before", "after"]);

    assert_eq!(
        types,
        ["list<list<number>>", "null", "list<number> or null"]
    );
    assert_eq!(
        messages_of_kind(
            &with_document(Dialect::MiniScript, source),
            DiagnosticKind::IndexOfNonIndexable
        ),
        [(6, "Cannot index a value of type null.".to_owned())]
    );
}
