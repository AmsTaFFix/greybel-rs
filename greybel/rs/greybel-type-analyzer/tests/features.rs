use greybel_core::Position;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Analyzer, CompletionItemKind, Dialect, FileRenames, SymbolKind};

use crate::support::features::{
    completion_labels, completions, definition_lines, edited_places, find, rename_project, starts,
    with_definitions_and_references, with_in_scope_and_unknown_members, with_members_after_dot,
    with_native_and_keyword, with_scoped_definitions,
};
use crate::support::workspace::load;
use crate::support::{PATH, documents, parse_markers, uri, with_document};

#[test]
fn should_complete_members_after_a_dot() {
    let (workspace, positions) = with_members_after_dot();

    let members = completions(&workspace, positions[0]);

    assert_eq!(
        members[..2],
        [
            (
                "name".to_owned(),
                CompletionItemKind::Property,
                "string".to_owned()
            ),
            (
                "speak".to_owned(),
                CompletionItemKind::Method,
                "function(): string".to_owned()
            ),
        ]
    );
    assert!(members.iter().any(|(label, ..)| label == "hasIndex"));
}

#[test]
fn should_complete_and_hover_variables_through_scope_values() {
    let (source, positions) = parse_markers(
        "globals.I = globals
        Cc = \"global\"
        I.|
        print I.|Cc",
    );
    let workspace = with_document(Dialect::MiniScript, &source);

    let labels = completion_labels(&workspace, PATH, positions[0]);
    let hover = Analyzer::new(&workspace)
        .hover(&uri(PATH), positions[1])
        .map(|hover| hover.text);

    assert!(labels.contains(&"I".to_owned()), "{labels:?}");
    assert!(labels.contains(&"Cc".to_owned()), "{labels:?}");
    assert_eq!(hover.as_deref(), Some("Cc: string"));
}

#[test]
fn should_complete_members_of_a_native_result_after_a_dot() {
    let (workspace, positions) = with_members_after_dot();

    let shell = completion_labels(&workspace, PATH, positions[1]);

    assert!(shell.contains(&"host_computer".to_owned()), "{shell:?}");
    assert!(shell.contains(&"hasIndex".to_owned()), "{shell:?}");
}

#[test]
fn should_complete_names_in_scope_nearest_first() {
    let (source, positions) = parse_markers(
        "count = 1
        f = function(count, extra)
          local = \"x\"
          |
        end function
        |",
    );
    let workspace = with_document(Dialect::MiniScript, &source);

    let inside = completions(&workspace, positions[0]);
    let outside = completions(&workspace, positions[1]);

    assert_eq!(
        find(&inside, "count"),
        Some((CompletionItemKind::Variable, "any".to_owned()))
    );
    assert_eq!(
        find(&inside, "local"),
        Some((CompletionItemKind::Variable, "string".to_owned()))
    );
    assert_eq!(
        find(&inside, "print").map(|(kind, _)| kind),
        Some(CompletionItemKind::Function)
    );
    assert_eq!(
        find(&outside, "count"),
        Some((CompletionItemKind::Variable, "number".to_owned()))
    );
    assert_eq!(find(&outside, "local"), None);
}

#[test]
fn should_follow_the_arguments_in_signature_help() {
    let (source, positions) = parse_markers(
        "// Adds.
        // @param {number} a - The first.
        add = function(a, b = 1)
          return a + b
        end function
        x = add(|1, |
        y = get_shell(\"root\", |)
        Thing = {}
        Thing.run = function(self, times)
        end function
        Thing.run(|",
    );
    let workspace = with_document(Dialect::GreyScript, &source);
    let help = |position| {
        Analyzer::new(&workspace)
            .signature_help(&uri(PATH), position)
            .into_iter()
            .next()
            .expect("in a call")
    };

    let first = help(positions[0]);
    let second = help(positions[1]);
    let native = help(positions[2]);
    let method = help(positions[3]);

    assert_eq!(first.label, "add(a: number, b: number = 1): number");
    assert_eq!(first.active_parameter, 0);
    assert_eq!(
        first.parameters[0].documentation.as_deref(),
        Some("The first.")
    );
    assert_eq!(
        first
            .documentation
            .and_then(|doc| doc.description)
            .as_deref(),
        Some("Adds.")
    );
    assert_eq!(second.active_parameter, 1);
    assert_eq!(
        native.label,
        "get_shell(user: string = \"\", password: string = \"\"): shell or null or string"
    );
    assert_eq!(native.active_parameter, 1);
    assert_eq!(method.label, "run(times: any): null");
}

#[test]
fn should_find_definitions_of_variables_parameters_and_properties() {
    let (workspace, positions) = with_definitions_and_references();

    let count = starts(Analyzer::new(&workspace).definition(&uri(PATH), positions[4]));
    let value = starts(Analyzer::new(&workspace).definition(&uri(PATH), positions[3]));
    let name = starts(Analyzer::new(&workspace).definition(&uri(PATH), positions[6]));

    assert_eq!(
        count,
        [
            (positions[0].line, positions[0].character),
            (positions[1].line, positions[1].character)
        ]
    );
    assert_eq!(value, [(positions[2].line, positions[2].character)]);
    assert_eq!(name, [(positions[5].line, positions[5].character)]);
}

#[test]
fn should_find_references_of_variables_and_properties() {
    let (workspace, positions) = with_definitions_and_references();

    let count = Analyzer::new(&workspace).references(&uri(PATH), positions[0]);
    let name = Analyzer::new(&workspace).references(&uri(PATH), positions[5]);

    assert_eq!(count.len(), 4);
    assert_eq!(name.len(), 2);
}

#[test]
fn should_find_and_rename_references_between_scope_entries_and_variables() {
    let (source, positions) = parse_markers(
        "globals.I = globals
        I.|Cc = \"x\"
        print |Cc",
    );
    let workspace = with_document(Dialect::MiniScript, &source);
    let analyzer = Analyzer::new(&workspace);

    let from_entry = analyzer.references(&uri(PATH), positions[0]);
    let from_variable = analyzer.references(&uri(PATH), positions[1]);
    let definitions = starts(analyzer.definition(&uri(PATH), positions[1]));
    let edits = analyzer
        .rename(&uri(PATH), positions[0], "Code")
        .expect("a scope variable");

    assert_eq!(from_entry.len(), 2);
    assert_eq!(from_variable.len(), 2);
    assert_eq!(definitions, [(positions[0].line, positions[0].character)]);
    assert_eq!(
        edited_places(&edits),
        [
            (PATH, positions[0].line, positions[0].character),
            (PATH, positions[1].line, positions[1].character)
        ]
    );
}

#[test]
fn should_find_definitions_in_other_files() {
    let provider: MemoryProvider = [
        ("/main.src", "#include \"lib.src\"\nprint helper"),
        ("/lib.src", "x = 1\nhelper = function\nend function"),
    ]
    .into_iter()
    .collect();
    let workspace = load(Dialect::Greybel, &provider, &["/main.src"]);

    let locations = Analyzer::new(&workspace).definition(&uri("/main.src"), Position::new(2, 8));

    assert_eq!(locations.len(), 1);
    assert_eq!(locations[0].uri, uri("/lib.src"));
    assert_eq!(locations[0].range.start, Position::new(2, 1));
}

#[test]
fn should_rename_every_reference_across_files() {
    let project = rename_project();

    let edits = Analyzer::new(&project.workspace)
        .rename(&uri(PATH), project.main[0], "assist")
        .expect("renameable");

    let places = edited_places(&edits);

    assert_eq!(
        places,
        [("/lib.src", 1, 1), ("/main.src", 2, 5), ("/main.src", 3, 1)]
    );
    assert!(
        edits
            .changes
            .values()
            .flatten()
            .all(|edit| edit.new_text == "assist")
    );
}

#[test]
fn should_prepare_a_rename_of_the_name_under_the_cursor() {
    let project = rename_project();

    let range = Analyzer::new(&project.workspace)
        .prepare_rename(&uri(PATH), project.main[0])
        .expect("a name");

    assert_eq!((range.start.character, range.end.character), (5, 11));
}

#[test]
fn should_rename_a_module_with_its_imports_and_its_type() {
    let provider = MemoryProvider::from_iter([
        (
            "memory:/project/main.src",
            "#import Bell from \"lib/bell.src\"\n// @param {Bell} bell\nuse = function(bell)\n  return bell.ring(Bell)\nend function\n",
        ),
        (
            "memory:/project/other.src",
            "#import Chime from \"lib/bell.src\"\nprint Chime.ring(1)\n",
        ),
        (
            "memory:/project/lib/bell.src",
            "// @type Bell\nBell = {}\nBell.ring = function(n)\n  return n\nend function\nmodule.exports = Bell\n",
        ),
    ]);
    let workspace = load(
        Dialect::Greybel,
        &provider,
        &["memory:/project/main.src", "memory:/project/other.src"],
    );
    let analyzer = Analyzer::new(&workspace);
    let places = |path: &str, position: Position| -> Vec<(String, u32)> {
        analyzer
            .rename(&uri(path), position, "Gong")
            .expect("an edit")
            .changes
            .iter()
            .flat_map(|(source, edits)| {
                edits
                    .iter()
                    .map(move |edit| (source.label(), edit.range.start.line))
            })
            .collect()
    };
    let module = places("memory:/project/lib/bell.src", Position::new(2, 1));
    let in_file = |name: &str| -> Vec<u32> {
        let mut lines: Vec<u32> = module
            .iter()
            .filter(|(label, _)| label.ends_with(name))
            .map(|&(_, line)| line)
            .collect();

        lines.sort_unstable();

        lines
    };

    assert_eq!(in_file("bell.src"), [1, 2, 3, 6]);
    assert_eq!(in_file("main.src"), [1, 2, 4]);
    assert!(
        in_file("other.src").is_empty(),
        "an import under another name stays"
    );

    let count = module.len();

    assert_eq!(
        places("memory:/project/lib/bell.src", Position::new(1, 11)).len(),
        count,
        "from the tag"
    );
    assert_eq!(
        places("memory:/project/main.src", Position::new(2, 12)).len(),
        count,
        "from an annotation"
    );

    let import = places("memory:/project/main.src", Position::new(1, 9));

    assert!(import.iter().all(|(label, _)| label.ends_with("main.src")));
}

#[test]
fn should_keep_imports_leading_to_renamed_files() {
    let provider = MemoryProvider::from_iter([
        (
            "memory:/project/main.src",
            "#import Bell from \"lib/bell.src\"\n#include \"./lib/log\"\nprint Bell\n",
        ),
        (
            "memory:/project/lib/bell.src",
            "#import Tone from \"tone.src\"\n#import Log from \"log.src\"\nmodule.exports = Tone\n",
        ),
        ("memory:/project/lib/tone.src", "module.exports = 1\n"),
        ("memory:/project/lib/log.src", "level = 1\n"),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &["memory:/project/main.src"]);
    let analyzer = Analyzer::new(&workspace);
    let edits = |renames: &[(&str, &str)]| -> Vec<(String, u32, String)> {
        let renames: Vec<_> = renames
            .iter()
            .map(|&(old, new)| (uri(old), uri(new)))
            .collect();

        analyzer
            .rename_files(FileRenames(&renames))
            .changes
            .iter()
            .flat_map(|(source, edits)| {
                edits.iter().map(move |edit| {
                    (
                        source.path().to_owned(),
                        edit.range.start.line,
                        edit.new_text.clone(),
                    )
                })
            })
            .collect()
    };
    let edit = |path: &str, line, text: &str| (path.to_owned(), line, text.to_owned());

    assert_eq!(
        edits(&[(
            "memory:/project/lib/bell.src",
            "memory:/project/sound/gong.src"
        )]),
        [
            edit("/memory:/project/lib/bell.src", 1, "../lib/tone.src"),
            edit("/memory:/project/lib/bell.src", 2, "../lib/log.src"),
            edit("/memory:/project/main.src", 1, "sound/gong.src"),
        ]
    );
    assert_eq!(
        edits(&[("memory:/project/lib", "memory:/project/base")]),
        [
            edit("/memory:/project/main.src", 1, "base/bell.src"),
            edit("/memory:/project/main.src", 2, "./base/log"),
        ]
    );
}

#[test]
fn should_rename_a_property_across_files() {
    let project = rename_project();

    let edits = Analyzer::new(&project.workspace)
        .rename(&uri("/lib.src"), project.lib[0], "total")
        .expect("a member");

    let places = edited_places(&edits);

    assert_eq!(places, [("/lib.src", 5, 5), ("/main.src", 2, 16)]);
}

#[test]
fn should_rename_a_parameter_in_param_tags() {
    let (source, positions) = parse_markers(
        "// Adds.\n// @param {number} [c|ount] How many.\n// @param {string} label\nadd = function(count, label)\n  return |count + label\nend function\n// @param {number} count\nother = function(count)\n  return count\nend function\nadd(1, \"a\")\nother(2)",
    );
    let workspace = with_document(Dialect::Greybel, &source);
    let analyzer = Analyzer::new(&workspace);

    let from_usage = analyzer
        .rename(&uri(PATH), positions[1], "total")
        .expect("a parameter");
    let from_tag = analyzer
        .rename(&uri(PATH), positions[0], "total")
        .expect("a tag name");
    let prepared_range = analyzer
        .prepare_rename(&uri(PATH), positions[0])
        .expect("a tag name");

    let expected = [(PATH, 2, 21), (PATH, 4, 16), (PATH, 5, 10)];

    assert_eq!(edited_places(&from_usage), expected);
    assert_eq!(edited_places(&from_tag), expected);
    assert_eq!(
        (prepared_range.start, prepared_range.end),
        (Position::new(2, 21), Position::new(2, 26))
    );
}

#[test]
fn should_refuse_to_rename_to_a_keyword_or_no_name() {
    let project = rename_project();
    let position = project.main[0];

    let keyword = Analyzer::new(&project.workspace).rename(&uri(PATH), position, "end");
    let two_words = Analyzer::new(&project.workspace).rename(&uri(PATH), position, "two words");
    let empty = Analyzer::new(&project.workspace).rename(&uri(PATH), position, "");

    assert!(keyword.is_none());
    assert!(two_words.is_none());
    assert!(empty.is_none());
}

#[test]
fn should_not_prepare_renaming_a_native() {
    let (workspace, positions) = with_native_and_keyword();

    let range = Analyzer::new(&workspace).prepare_rename(&uri(PATH), positions[0]);

    assert!(range.is_none());
}

#[test]
fn should_not_rename_a_keyword() {
    let (workspace, positions) = with_native_and_keyword();

    let edits = Analyzer::new(&workspace).rename(&uri(PATH), positions[1], "y");

    assert!(edits.is_none());
}

#[test]
fn should_list_assignments_as_document_symbols() {
    let source = "Foo = {}\nFoo.New = function(a)\n  inner = a\n  if a then\n    deep = 1\n  end if\nend function\nfor i in range(3)\n  total = i\nend for\nlist = [1]\nlist[0] = 2";
    let workspace = with_document(Dialect::MiniScript, source);

    let symbols = Analyzer::new(&workspace).document_symbols(&uri(PATH));

    let symbol_tree: Vec<(String, SymbolKind, Vec<String>)> = symbols
        .iter()
        .map(|symbol| {
            let children = symbol
                .children
                .iter()
                .map(|child| child.name.clone())
                .collect();

            (symbol.name.clone(), symbol.kind, children)
        })
        .collect();

    assert_eq!(
        symbol_tree,
        [
            (
                "Foo".to_owned(),
                SymbolKind::Variable,
                vec!["New".to_owned()]
            ),
            ("total".to_owned(), SymbolKind::Variable, vec![]),
            ("list".to_owned(), SymbolKind::Variable, vec![]),
            ("list[0]".to_owned(), SymbolKind::Property, vec![]),
        ]
    );

    let new = &symbols[0].children[0];
    let inner: Vec<&str> = new
        .children
        .iter()
        .map(|child| child.name.as_str())
        .collect();

    assert_eq!(inner, ["inner", "deep"]);
    assert_eq!(
        (symbols[0].range.start.line, symbols[0].range.end.line),
        (1, 7)
    );
    assert_eq!((new.range.start.line, new.range.end.line), (2, 7));
    assert_eq!(
        (
            new.selection_range.start.character,
            new.selection_range.end.character
        ),
        (1, 8)
    );
}

#[test]
fn should_find_definitions_by_scope_and_entry() {
    let (workspace, positions) = with_scoped_definitions();

    let lines: Vec<Vec<u32>> = positions
        .iter()
        .map(|&position| definition_lines(&workspace, position))
        .collect();

    assert_eq!(lines[0], [7]);
    assert_eq!(lines[1], [13]);
    assert_eq!(lines[2], [17]);
    assert_eq!(lines[3], [20]);
}

#[test]
fn should_find_references_of_a_map_literal_entry() {
    let (workspace, positions) = with_scoped_definitions();

    let references = Analyzer::new(&workspace).references(&uri(PATH), positions[2]);

    assert_eq!(references.len(), 2);
}

#[test]
fn should_find_definitions_of_methods_in_their_classes() {
    let source = "// @type Bar
        Bar = {}
        Bar.test = function(functionName)
          return self
        end function
        // @type Moo
        Moo = new Bar
        Moo.test = function
        end function
        // @type Foo
        Foo = new Bar
        // @return {Foo}
        Foo.New = function(message)
          return new Foo
        end function
        // @return {Moo|Foo}
        pick = function
        end function
        test = Foo.New
        test.test
        either = pick
        either.test
        Foo = \"was\"
        print Foo";
    let workspace = with_document(Dialect::Greybel, source);

    let instance = definition_lines(&workspace, Position::new(20, 14));
    let either = definition_lines(&workspace, Position::new(22, 16));
    let reassigned_lines = definition_lines(&workspace, Position::new(24, 15));

    assert_eq!(instance, [3]);
    assert_eq!(either, [3, 8]);
    assert_eq!(reassigned_lines, [11, 23]);
}

#[test]
fn should_complete_what_is_in_scope() {
    let (workspace, positions) = with_in_scope_and_unknown_members();

    let top = completion_labels(&workspace, PATH, positions[0]);

    assert!(top.iter().any(|name| name == "bar"));
    assert!(!top.iter().any(|name| name == "foo" || name == "test"));
}

#[test]
fn should_exclude_internal_globals_from_completion() {
    let workspace = with_document(Dialect::GreyScript, "x = ");

    let labels = completion_labels(&workspace, PATH, Position::new(1, 5));

    assert!(labels.iter().any(|name| name == "get_shell"), "{labels:?}");
    assert!(
        !labels.iter().any(|name| name == "__get_internal_greybel"),
        "{labels:?}"
    );
}

#[test]
fn should_exclude_variables_the_parser_adds_from_completion() {
    for (source, names) in [
        ("[a, b] = [1, 2]\n", vec!["a", "b"]),
        ("for [a, b] in [[1, 2]]\nend for\n", vec!["a", "b"]),
        (
            "x = 1\nswitch x + 1\ncase 1\n\ty = 1\nend switch\n",
            vec!["x", "y"],
        ),
        (
            "__data = 1\nfor item in [1]\nend for\n",
            vec!["__data", "item", "__item_idx"],
        ),
    ] {
        let workspace = with_document(Dialect::Greybel, source);
        let line = u32::try_from(source.lines().count() + 1).unwrap();
        let variables: Vec<String> = completions(&workspace, Position::new(line, 1))
            .into_iter()
            .filter(|(label, kind, _)| {
                *kind == CompletionItemKind::Variable
                    && (label.starts_with("__") || source.contains(label.as_str()))
            })
            .map(|(label, ..)| label)
            .collect();

        assert_eq!(variables, names, "{source}");
    }
}

#[test]
fn should_exclude_variables_the_parser_adds_to_an_included_file_from_completion() {
    let workspace = documents::load(
        Dialect::Greybel,
        &[
            ("/main.src", "#include \"lib.src\"\n"),
            ("/lib.src", "[left, right] = [1, 2]"),
        ],
    );

    let labels = completion_labels(&workspace, "/main.src", Position::new(2, 1));

    assert!(labels.iter().any(|name| name == "left"), "{labels:?}");
    assert!(!labels.iter().any(|name| name == "__d0"), "{labels:?}");
}

#[test]
fn should_complete_map_functions_not_custom_methods_on_an_unknown_value() {
    let (workspace, positions) = with_in_scope_and_unknown_members();

    let members = completion_labels(&workspace, PATH, positions[1]);

    assert!(members.iter().any(|name| name == "hasIndex"));
    assert!(!members.iter().any(|name| name == "test"));
}

#[test]
fn should_hover_the_keys_of_the_custom_object_with_its_signature() {
    let source = "get_custom_object.count = 1\nset = function\n  get_custom_object.name = \"n\"\nend function\nx = get_custom_object";
    let workspace = with_document(Dialect::GreyScript, source);

    let hover = Analyzer::new(&workspace)
        .hover(&uri(PATH), Position::new(5, 6))
        .map(|hover| hover.text);

    assert_eq!(
        hover.as_deref(),
        Some(
            "get_custom_object: function(): map {\n  \"count\": number,\n  \"name\": string,\n  [any]: any\n}"
        )
    );
}

#[test]
fn should_hover_the_keys_of_a_returned_map_but_not_of_a_custom_type() {
    let source = "makeUser = function(n)\n  return {\"name\": n}\nend function\n// @type Point\n// @property {number} x\nPoint = {\"x\": 1}\n// @return {Point}\nmakePoint = function\n  return new Point\nend function";
    let workspace = with_document(Dialect::GreyScript, source);
    let hover = |line| {
        Analyzer::new(&workspace)
            .hover(&uri(PATH), Position::new(line, 2))
            .map(|hover| hover.text)
    };

    let user = hover(1);
    let point = hover(8);

    assert_eq!(
        user.as_deref(),
        Some("makeUser: function(n: any): map {\n  \"name\": any\n}")
    );
    assert_eq!(point.as_deref(), Some("makePoint: function(): Point"));
}

#[test]
fn should_find_every_key_assignment_as_the_definition_of_the_custom_object() {
    let source = "get_custom_object.count = 1\nset = function\n  get_custom_object[\"name\"] = \"n\"\nend function\nget_custom_object.count = 2\nx = get_custom_object";
    let workspace = with_document(Dialect::GreyScript, source);

    let lines = definition_lines(&workspace, Position::new(6, 6));

    assert_eq!(lines, [1, 3, 5]);
}

#[test]
fn should_mark_deprecated_functions_in_hovers_and_completions() {
    let source = "// Adds two numbers.\n// @deprecated Use add instead.\nsum = function(a, b)\n  return a + b\nend function\nx = sum(1, 2)\nsu";
    let workspace = with_document(Dialect::Greybel, source);
    let analyzer = Analyzer::new(&workspace);

    let hover = analyzer
        .hover(&uri(PATH), Position::new(6, 6))
        .expect("a hover");
    let item = analyzer
        .completions(&uri(PATH), Position::new(7, 3))
        .into_iter()
        .find(|item| item.label == "sum")
        .expect("a completion for sum");

    assert_eq!(
        hover
            .documentation
            .and_then(|documentation| documentation.description),
        Some("Deprecated: Use add instead.\n\nAdds two numbers.".to_owned())
    );
    assert!(item.has_deprecation);
}

#[test]
fn should_complete_the_string_keys_of_a_map_inside_brackets() {
    let (source, positions) = parse_markers(
        "m = {\"name\": \"x\", \"port\": 22}\nprint m[\"p|\"]\nprint m[\"name\"] + |",
    );
    let workspace = with_document(Dialect::Greybel, &source);
    let analyzer = Analyzer::new(&workspace);

    let keys = analyzer.completions(&uri(PATH), positions[0]);
    let after = completion_labels(&workspace, PATH, positions[1]);
    let edits: Vec<_> = keys
        .iter()
        .map(|item| {
            (
                item.label.as_str(),
                item.text_edit.as_ref().map(|edit| edit.range.start),
            )
        })
        .collect();

    assert_eq!(
        edits,
        [
            ("name", Some(Position::new(2, 10))),
            ("port", Some(Position::new(2, 10)))
        ]
    );
    assert!(after.contains(&"print".to_owned()), "{after:?}");
}

#[test]
fn should_list_declared_types_as_symbols() {
    let source = "x = 1\n// @type Point\n// @property {number} n\n// @function length\n// @return {number}\ny = 2";
    let workspace = with_document(Dialect::Greybel, source);
    let analyzer = Analyzer::new(&workspace);

    let symbols = analyzer.document_symbols(&uri(PATH));
    let symbol_tree: Vec<_> = symbols
        .iter()
        .map(|symbol| {
            let children: Vec<_> = symbol
                .children
                .iter()
                .map(|child| (child.name.as_str(), child.kind, child.selection_range.start))
                .collect();

            (
                symbol.name.as_str(),
                symbol.kind,
                symbol.selection_range.start,
                children,
            )
        })
        .collect();
    let found_symbols = analyzer.workspace_symbols("Poin");

    assert_eq!(
        symbol_tree,
        [
            ("x", SymbolKind::Variable, Position::new(1, 1), vec![]),
            (
                "Point",
                SymbolKind::Type,
                Position::new(2, 10),
                vec![
                    ("n", SymbolKind::Property, Position::new(3, 23)),
                    ("length", SymbolKind::Function, Position::new(4, 14)),
                ]
            ),
            ("y", SymbolKind::Variable, Position::new(6, 1), vec![]),
        ]
    );
    assert_eq!(found_symbols[0].name, "Point");
}

#[test]
fn should_nest_member_assignments_under_the_symbol_of_their_owner() {
    let source = "App.utils = {}\nApp.utils.format = function(x)\nend function\nApp.utils.trim = 1\nOther.x = 2\nm[\"k\"].y = 3";
    let workspace = with_document(Dialect::GreyScript, source);

    let symbols = Analyzer::new(&workspace).document_symbols(&uri(PATH));
    let symbol_tree: Vec<(&str, Vec<&str>)> = symbols
        .iter()
        .map(|symbol| {
            let children = symbol
                .children
                .iter()
                .map(|child| child.name.as_str())
                .collect();

            (symbol.name.as_str(), children)
        })
        .collect();

    assert_eq!(
        symbol_tree,
        [
            ("App.utils", vec!["format", "trim"]),
            ("Other.x", vec![]),
            ("m[\"k\"].y", vec![]),
        ]
    );
}

#[test]
fn should_list_classes_with_their_members_as_document_symbols() {
    let source = "class Animal\n  tags = []\n  constructor(name)\n    self.name = name\n  end function\nend class\nclass Dog extends Animal\n  sound = \"woof\"\n  bark()\n    return self.sound\n  end function\nend class";
    let workspace = with_document(Dialect::Greybel, source);

    let symbols = Analyzer::new(&workspace).document_symbols(&uri(PATH));

    let symbol_tree: Vec<(String, SymbolKind, Vec<String>)> = symbols
        .iter()
        .map(|symbol| {
            let children = symbol
                .children
                .iter()
                .map(|child| child.name.clone())
                .collect();

            (symbol.name.clone(), symbol.kind, children)
        })
        .collect();

    assert_eq!(
        symbol_tree,
        [
            (
                "Animal".to_owned(),
                SymbolKind::Class,
                vec!["tags".to_owned(), "constructor".to_owned()]
            ),
            (
                "Dog".to_owned(),
                SymbolKind::Class,
                vec!["sound".to_owned(), "bark".to_owned()]
            ),
        ]
    );
}

#[test]
fn should_list_exported_and_anonymous_classes_as_document_symbols() {
    let source = "export class Dog\n  bark()\n    return 1\n  end function\nend class\nItem = class extends Dog\n  size = 1\nend class\nexport Box = class\nend class";
    let workspace = with_document(Dialect::Greybel, source);

    let symbols = Analyzer::new(&workspace).document_symbols(&uri(PATH));

    let symbol_tree: Vec<(String, SymbolKind, Vec<String>)> = symbols
        .iter()
        .map(|symbol| {
            let children = symbol
                .children
                .iter()
                .map(|child| child.name.clone())
                .collect();

            (symbol.name.clone(), symbol.kind, children)
        })
        .collect();

    assert_eq!(
        symbol_tree,
        [
            ("Dog".to_owned(), SymbolKind::Class, vec!["bark".to_owned()]),
            (
                "Item".to_owned(),
                SymbolKind::Class,
                vec!["size".to_owned()]
            ),
            ("Box".to_owned(), SymbolKind::Class, Vec::new()),
        ]
    );
}

#[test]
fn should_find_the_references_of_an_exported_class_like_an_exported_variable() {
    let references = |lib: &str, at: Position| {
        let provider = MemoryProvider::from_iter([
            ("/lib.src", lib),
            (
                PATH,
                "#import {Dog} from \"lib.src\"\nd = Dog.create\n#import lib from \"lib.src\"\ne = lib.Dog",
            ),
        ]);
        let workspace = load(Dialect::Greybel, &provider, &[PATH]);
        let mut places: Vec<(String, u32, u32)> = Analyzer::new(&workspace)
            .references(&uri("/lib.src"), at)
            .into_iter()
            .map(|location| {
                (
                    location.uri.path().to_owned(),
                    location.range.start.line,
                    location.range.start.character,
                )
            })
            .collect();

        places.sort();
        places.dedup();

        places
    };

    let variable = references("export Dog = {}\nx = Dog", Position::new(1, 9));
    let class = references("export class Dog\nend class\nx = Dog", Position::new(1, 15));

    let in_main = |places: &[(String, u32, u32)]| {
        places
            .iter()
            .filter(|(path, ..)| path == PATH)
            .cloned()
            .collect::<Vec<_>>()
    };

    assert_eq!(
        class[..2],
        [
            ("/lib.src".to_owned(), 1, 14),
            ("/lib.src".to_owned(), 3, 5)
        ]
    );
    assert_eq!(in_main(&class), in_main(&variable));
    assert_eq!(
        in_main(&class),
        [
            (PATH.to_owned(), 1, 10),
            (PATH.to_owned(), 2, 5),
            (PATH.to_owned(), 4, 9)
        ]
    );
}

#[test]
fn should_complete_the_class_id_but_not_its_static_field() {
    let (source, positions) = parse_markers(
        "class Dog\n  bark()\n    return 1\n  end function\nend class\nd = Dog.create\nd.|\nDog.|",
    );
    let workspace = with_document(Dialect::Greybel, &source);

    let instance = completion_labels(&workspace, PATH, positions[0]);
    let class = completion_labels(&workspace, PATH, positions[1]);

    assert!(instance.iter().any(|label| label == "classID"));
    assert!(!instance.iter().any(|label| label == "__classID"));
    assert!(!class.iter().any(|label| label == "__classID"));
    assert!(class.iter().any(|label| label == "bark"));
}

#[test]
fn should_rename_a_class_at_its_name_and_uses_only() {
    let source = "class Dog\n  sound = \"woof\"\n  bark()\n    return 1\n  end function\nend class\nd = Dog.create\nx = Dog.sound";
    let workspace = with_document(Dialect::Greybel, source);

    let edits = Analyzer::new(&workspace)
        .rename(&uri(PATH), Position::new(1, 8), "Hound")
        .expect("renameable");

    assert_eq!(
        edited_places(&edits),
        [
            ("/main.src", 1, 7),
            ("/main.src", 7, 5),
            ("/main.src", 8, 5)
        ]
    );
}

#[test]
fn should_keep_the_key_of_a_shorthand_when_renaming() {
    let (source, positions) = parse_markers(
        "name = \"a\"\nm = {name}\n{name} = {\"name\": 1}\nprint |name\nprint m.na|me",
    );
    let workspace = with_document(Dialect::Greybel, &source);
    let analyzer = Analyzer::new(&workspace);
    let texts = |position, name: &str| {
        let edits = analyzer
            .rename(&uri(PATH), position, name)
            .expect("renameable");
        let mut texts: Vec<String> = edits
            .changes
            .values()
            .flatten()
            .map(|edit| edit.new_text.clone())
            .collect();

        texts.sort();

        texts
    };

    let variable = texts(positions[0], "label");
    let key = texts(positions[1], "title");

    assert_eq!(
        variable,
        ["\"name\": label", "label", "label", "name as label"]
    );
    assert_eq!(key, ["\"title\": name", "title"]);
}

#[test]
fn should_go_to_the_class_name_from_generated_members() {
    let (source, positions) = parse_markers(
        "class |Dog\n  tags = []\n  bark()\n    return 1\n  end function\nend class\nd = Dog.cr|eate\nc = @Dog.con|structor",
    );
    let workspace = with_document(Dialect::Greybel, &source);
    let analyzer = Analyzer::new(&workspace);

    let create = starts(analyzer.definition(&uri(PATH), positions[1]));
    let constructor = starts(analyzer.definition(&uri(PATH), positions[2]));

    assert_eq!(create, [(positions[0].line, positions[0].character)]);
    assert_eq!(constructor, [(positions[0].line, positions[0].character)]);
}

#[test]
fn should_hover_class_fields_in_the_class_body() {
    let (source, positions) = parse_markers(
        "class Dog\n  t|ags = []\n  static so|und = \"woof\"\n  private a|ge = 1\n  constructor(name)\n    self.name = name\n  end function\nend class",
    );
    let workspace = with_document(Dialect::Greybel, &source);
    let analyzer = Analyzer::new(&workspace);
    let text = |position| analyzer.hover(&uri(PATH), position).map(|hover| hover.text);

    assert_eq!(text(positions[0]).as_deref(), Some("tags: list<unknown>"));
    assert_eq!(text(positions[1]).as_deref(), Some("sound: string"));
    assert_eq!(text(positions[2]).as_deref(), Some("age: number"));
}

#[test]
fn should_hover_type_names_in_code_and_comments() {
    let (source, positions) = parse_markers(
        "// @type Po|int\n// @property {num|ber} x\n\n// @typedef {list<number>} Id\n\ntype Re|po extends map\n  name: string\nend type\nf = function(r: Rep|o, i: I|d): Point\nend function\n// @param {Re|po} r\ng = function(r)\nend function",
    );
    let workspace = with_document(Dialect::Greybel, &source);
    let analyzer = Analyzer::new(&workspace);
    let text = |position| analyzer.hover(&uri(PATH), position).map(|hover| hover.text);
    let repo = "type Repo {\n  \"name\": string\n}";

    assert_eq!(
        text(positions[0]).as_deref(),
        Some("type Point {\n  \"x\": number\n}")
    );
    assert_eq!(text(positions[1]).as_deref(), Some("type number"));
    assert_eq!(text(positions[2]).as_deref(), Some(repo));
    assert_eq!(text(positions[3]).as_deref(), Some(repo));
    assert_eq!(
        text(positions[4]).as_deref(),
        Some("type Id = list<number>")
    );
    assert_eq!(text(positions[5]).as_deref(), Some(repo));
}

#[test]
fn should_hover_a_declared_member_standing_on_its_own_name_in_the_type_comment() {
    let (source, positions) =
        parse_markers("// @type Shape\n// @function |area\n//   @returns {number}\nShape = {}");
    let workspace = with_document(Dialect::Greybel, &source);
    let analyzer = Analyzer::new(&workspace);

    let hover = analyzer
        .hover(&uri(PATH), positions[0])
        .map(|hover| hover.text);

    assert_eq!(hover.as_deref(), Some("area: function(): number"));
}

#[test]
fn should_hover_an_api_type_name_with_what_typeof_returns() {
    let (source, positions) =
        parse_markers("f = function(m: metax|ploit, s: sh|ell, n: num|ber)\nend function");
    let workspace = with_document(Dialect::Greybel, &source);
    let analyzer = Analyzer::new(&workspace);
    let hover = |position| {
        analyzer.hover(&uri(PATH), position).map(|hover| {
            let description = hover
                .documentation
                .and_then(|documentation| documentation.description);

            (hover.text, description)
        })
    };

    assert_eq!(
        hover(positions[0]),
        Some((
            "type metaxploit".to_owned(),
            Some("`typeof` returns `\"MetaxploitLib\"` for `metaxploit` objects.".to_owned())
        ))
    );
    assert_eq!(
        hover(positions[1]),
        Some((
            "type shell".to_owned(),
            Some("`typeof` returns `\"shell\"` for `shell` objects.".to_owned())
        ))
    );
    assert_eq!(hover(positions[2]), Some(("type number".to_owned(), None)));
}

#[test]
fn should_list_exports_enums_types_and_switch_assignments_as_document_symbols() {
    let source = "export shoot = function(x)\n  hit = x\nend function\nenum Color\n  Red\n  Green\nend enum\ntype Point\n  x: number\nend type\nswitch 1\n  case 1\n    picked = 1\nend switch";
    let workspace = with_document(Dialect::Greybel, source);

    let symbols = Analyzer::new(&workspace).document_symbols(&uri(PATH));

    let symbol_tree: Vec<(String, SymbolKind, Vec<String>)> = symbols
        .iter()
        .map(|symbol| {
            let children = symbol
                .children
                .iter()
                .map(|child| child.name.clone())
                .collect();

            (symbol.name.clone(), symbol.kind, children)
        })
        .collect();

    assert_eq!(
        symbol_tree,
        [
            (
                "shoot".to_owned(),
                SymbolKind::Function,
                vec!["hit".to_owned()]
            ),
            (
                "Color".to_owned(),
                SymbolKind::Enum,
                vec!["Red".to_owned(), "Green".to_owned()]
            ),
            ("Point".to_owned(), SymbolKind::Type, vec!["x".to_owned()]),
            ("picked".to_owned(), SymbolKind::Variable, Vec::new()),
        ]
    );
}

#[test]
fn should_find_the_member_accesses_of_importing_files_from_an_export() {
    let workspace = crate::support::documents::with_exported_module();
    let analyzer = Analyzer::new(&workspace);

    let references_at = |path: &str, position: Position| -> Vec<(String, u32, u32)> {
        analyzer
            .references(&uri(path), position)
            .into_iter()
            .map(|location| {
                (
                    location
                        .uri
                        .to_string()
                        .rsplit('/')
                        .next()
                        .unwrap_or_default()
                        .to_owned(),
                    location.range.start.line,
                    location.range.start.character,
                )
            })
            .collect()
    };
    let sites = [
        ("game.src".to_owned(), 1, 8),
        ("game.src".to_owned(), 5, 3),
        ("main.src".to_owned(), 3, 8),
        ("main.src".to_owned(), 5, 6),
    ];

    assert_eq!(
        (
            references_at("/game.src", Position::new(1, 8)),
            references_at("/main.src", Position::new(5, 6))
        ),
        (sites.to_vec(), sites.to_vec())
    );
}

#[test]
fn should_find_the_member_accesses_of_importing_files_from_a_module_exports_map() {
    let workspace = crate::support::documents::with_module_exports_map();
    let analyzer = Analyzer::new(&workspace);

    let references_at = |path: &str, position: Position| -> Vec<(String, u32, u32)> {
        analyzer
            .references(&uri(path), position)
            .into_iter()
            .map(|location| {
                (
                    location
                        .uri
                        .to_string()
                        .rsplit('/')
                        .next()
                        .unwrap_or_default()
                        .to_owned(),
                    location.range.start.line,
                    location.range.start.character,
                )
            })
            .collect()
    };
    let sites = [
        ("game.src".to_owned(), 1, 1),
        ("game.src".to_owned(), 5, 3),
        ("game.src".to_owned(), 7, 20),
        ("game.src".to_owned(), 7, 29),
        ("main.src".to_owned(), 3, 8),
        ("main.src".to_owned(), 5, 6),
    ];

    assert_eq!(
        (
            references_at("/game.src", Position::new(1, 1)),
            references_at("/main.src", Position::new(5, 6))
        ),
        (sites.to_vec(), sites.to_vec())
    );
}

#[test]
fn should_find_the_index_assignment_from_a_constant_key_member() {
    let (source, positions) = parse_markers(
        "b = \"some\"\nx = \"entities\"\nfoo = {}\nfoo[|b + x] = [1]\nprint foo.some|entities",
    );
    let workspace = with_document(Dialect::MiniScript, &source);
    let analyzer = Analyzer::new(&workspace);
    let definitions = starts(analyzer.definition(&uri(PATH), positions[1]));
    let labels = completion_labels(&workspace, PATH, positions[1]);

    assert_eq!(definitions, [(positions[0].line, positions[0].character)]);
    assert!(labels.contains(&"someentities".to_owned()), "{labels:?}");
}

#[test]
fn should_type_a_field_of_a_subclass_with_its_own_declaration() {
    let (source, positions) = parse_markers(
        "class Base\n  kind = 1\n  constructor(x)\n    self.x = x\n  end function\nend class\nclass Child extends Base\n  |kind = \"child\"\n  constructor(x)\n    super.constructor(x)\n  end function\nend class\nchild = Child.create(1)\nprint child.ki|nd",
    );
    let workspace = with_document(Dialect::Greybel, &source);
    let analyzer = Analyzer::new(&workspace);
    let hover = analyzer
        .hover(&uri(PATH), positions[1])
        .map(|hover| hover.text);
    let definition = starts(analyzer.definition(&uri(PATH), positions[1]));

    assert_eq!(hover.as_deref(), Some("kind: string"));
    assert_eq!(definition, [(positions[0].line, positions[0].character)]);
}

#[test]
fn should_find_and_rename_a_method_used_through_its_quoted_name() {
    let (source, positions) = parse_markers(
        "Bell = {}
Bell.|ring = function(n)
  return n
end function
Bell[|\"ring\"](2)
once = @Bell[|\"ring\"]
again = Bell[|\"ring\"]",
    );
    let workspace = with_document(Dialect::Greybel, &source);
    let analyzer = Analyzer::new(&workspace);
    let places = [(2, 6), (5, 7), (6, 15), (7, 15)];

    for position in positions {
        let mut references = starts(analyzer.references(&uri(PATH), position));
        let edits = analyzer
            .rename(&uri(PATH), position, "chime")
            .expect("a renameable method");

        references.sort_unstable();
        assert_eq!(references, places);
        assert_eq!(
            edited_places(&edits),
            places.map(|(line, character)| (PATH, line, character))
        );
    }
}

#[test]
fn should_not_link_an_overwritten_module_exports_variable_to_imports() {
    let provider = MemoryProvider::from_iter([
        (
            "memory:/project/main.src",
            "#import Bell from \"lib/bell.src\"\nprint Bell\n",
        ),
        (
            "memory:/project/lib/bell.src",
            "Bell = {}\nmodule.exports = Bell\nmodule.exports = {}\n",
        ),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &["memory:/project/main.src"]);
    let edit = Analyzer::new(&workspace)
        .rename(
            &uri("memory:/project/lib/bell.src"),
            Position::new(1, 1),
            "Gong",
        )
        .expect("an edit");
    let files: Vec<String> = edit
        .changes
        .keys()
        .map(greybel_type_analyzer::Uri::label)
        .collect();

    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].ends_with("bell.src"), "{files:?}");
}

#[test]
fn should_not_prepare_rename_for_a_type_only_namesake_without_edits() {
    let provider = MemoryProvider::from_iter([
        ("memory:/project/types.src", "// @type Bell\nBell = {}\n"),
        (
            "memory:/project/main.src",
            "#include type \"types.src\"\n// @param {Bell} bell\nuse = function(bell)\n  return bell\nend function\n",
        ),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &["memory:/project/main.src"]);
    let analyzer = Analyzer::new(&workspace);
    let main = uri("memory:/project/main.src");
    let position = Position::new(2, 12);

    if analyzer.prepare_rename(&main, position).is_some() {
        let edit = analyzer
            .rename(&main, position, "Gong")
            .expect("renameable when prepare_rename succeeded");

        assert!(
            !edit.changes.is_empty(),
            "prepare_rename accepted a rename that produces no edits"
        );
    }
}

#[test]
fn should_rename_a_type_also_where_only_the_types_of_its_file_are_read() {
    let provider = MemoryProvider::from_iter([
        ("memory:/project/types.src", "// @type Bell\nBell = {}\n"),
        (
            "memory:/project/main.src",
            "#include type \"types.src\"\n// @param {Bell} bell\nuse = function(bell)\n  return bell\nend function\n",
        ),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &["memory:/project/main.src"]);
    let edit = Analyzer::new(&workspace)
        .rename(
            &uri("memory:/project/types.src"),
            Position::new(1, 11),
            "Gong",
        )
        .expect("an edit");
    let counts: Vec<usize> = edit.changes.values().map(Vec::len).collect();

    assert_eq!(counts, [1, 2], "{edit:?}");
}

#[test]
fn should_link_the_variable_that_a_module_exports_last() {
    for (exports, count) in [
        ("module.exports = {}\nmodule.exports = Bell\n", 2),
        ("module.exports = Bell\nmodule.exports.size = 1\n", 2),
        ("module.exports = Bell\nmodule.exports = Chime\n", 1),
        ("module.exports = @Bell\n", 2),
        ("module.exports = new Bell\n", 1),
        ("module.exports = @Bell.ring\n", 1),
    ] {
        let source = format!("Bell = {{}}\nChime = {{}}\n{exports}");
        let provider = MemoryProvider::from_iter([
            (
                "memory:/project/main.src",
                "#import Bell from \"bell.src\"\nprint Bell\n",
            ),
            ("memory:/project/bell.src", source.as_str()),
        ]);
        let workspace = load(Dialect::Greybel, &provider, &["memory:/project/main.src"]);
        let edit = Analyzer::new(&workspace)
            .rename(
                &uri("memory:/project/bell.src"),
                Position::new(1, 1),
                "Gong",
            )
            .expect("an edit");

        assert_eq!(edit.changes.len(), count, "{exports}");
    }
}

#[test]
fn should_rename_an_exported_variable_with_the_type_of_its_name() {
    let provider = MemoryProvider::from_iter([
        (
            "memory:/project/bell.src",
            "// @type Bell\nexport Bell = {}\nBell.size = 1\n",
        ),
        (
            "memory:/project/main.src",
            "#import {Bell} from \"bell.src\"\n// @param {Bell} bell\nuse = function(bell)\n  return bell.size + Bell.size\nend function\n",
        ),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &["memory:/project/main.src"]);
    let analyzer = Analyzer::new(&workspace);

    for (path, position) in [
        ("memory:/project/bell.src", Position::new(1, 11)),
        ("memory:/project/bell.src", Position::new(2, 8)),
        ("memory:/project/main.src", Position::new(2, 12)),
    ] {
        let edit = analyzer
            .rename(&uri(path), position, "Gong")
            .expect("an edit");
        let lines: Vec<Vec<u32>> = edit
            .changes
            .values()
            .map(|edits| {
                let mut lines: Vec<u32> = edits.iter().map(|edit| edit.range.start.line).collect();

                lines.sort_unstable();

                lines
            })
            .collect();

        assert_eq!(lines, [vec![1, 2, 3], vec![1, 2, 4]], "{path} {position:?}");
    }
}
