use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Analyzer, DiagnosticKind, DiagnosticOptions, Dialect, Severity};

use crate::support::diagnostics::{
    IDLE_NAMES, TEMPLATE_BOUNDS, diagnostics, export_reports, messages_of_kind, module_reads,
    severities, to_owned_messages, with_exports, with_missing_files, with_module_scope,
};
use crate::support::workspace::{kinds, load};
use crate::support::{PATH, globals, uri, with_document};

#[test]
fn should_report_calls_with_more_arguments_than_parameters() {
    let source = r#"f = function(a, b = 1)
        end function
        f
        f(1, 2)
        f(1, 2, 3)
        m = {}
        m.g = function(self, a)
        end function
        m.g
        m.g(1, 2)
        g = @m.g
        g(m, 1)
        print("a", "b", "c")
        unknown_value = rnd
        unknown_value(1, 2, 3)
        either = @f
        either = function(a, b, c)
        end function
        either(1, 2, 3)"#;
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::CallArityMismatch);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (5, "Expected at most 2 arguments but got 3."),
            (10, "Expected at most 1 arguments but got 2."),
            (13, "Expected at most 2 arguments but got 3."),
        ])
    );
}

#[test]
fn should_warn_about_arity_mismatches_by_default() {
    let kind = DiagnosticKind::CallArityMismatch;

    let severity = kind.default_severity();

    assert_eq!(severity, Severity::Warning);
}

#[test]
fn should_report_missing_files_where_greyscript_names_them() {
    let workspace = load(Dialect::GreyScript, &with_missing_files(), &[PATH]);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::MissingImport);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (1, "Cannot find the imported file \"lib.src\"."),
            (2, "Cannot find the imported file \"/other.src\"."),
        ])
    );
}

#[test]
fn should_report_missing_files_where_greybel_names_them() {
    let workspace = load(Dialect::Greybel, &with_missing_files(), &[PATH]);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::MissingImport);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[(1, "Cannot find the imported file \"lib.src\".")])
    );
}

#[test]
fn should_report_statements_after_a_terminator_as_dead() {
    let source = "f = function\n  return 1\n  x = 2\n  y = 3\nend function\nwhile true\n  if true then\n    break\n  end if\n  z = 1\n  continue\n  print 1\nend while";
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::DeadCodeAfterTerminator);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (3, "Unreachable code after return."),
            (12, "Unreachable code after continue."),
        ])
    );
}

#[test]
fn should_report_statements_after_every_path_ended_as_dead() {
    let source = "f = function(x)\n  if x then\n    return 1\n  else\n    return 2\n  end if\n  print 3\n  print 4\nend function\nwhile true\nend while\nprint 5";
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::DeadCodeAfterTerminator);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (7, "Unreachable code after if."),
            (12, "Unreachable code after while.")
        ])
    );
}

#[test]
fn should_report_statements_after_a_call_that_does_not_return_as_dead() {
    let source = "ready = 1 or exit(\"never\")\nprint ready\nexit(\"done\")\nprint 1";
    let workspace = with_document(Dialect::GreyScript, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::DeadCodeAfterTerminator);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[(4, "Unreachable code after exit.")])
    );
}

#[test]
fn should_report_map_literals_spelling_a_key_twice() {
    let source = "m = {\"a\": 1, \"b\": 2, \"a\": 3, 1: 0, 1.0: 1}";
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::DuplicateKey);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (1, "Duplicate key \"a\" in the map literal."),
            (1, "Duplicate key 1.0 in the map literal."),
        ])
    );
}

#[test]
fn should_report_calling_or_indexing_what_cannot_be() {
    let source = r#"n = 1
        n(2)
        n
        x = n[0]
        f = function
        end function
        y = @f
        z = y[0]
        mixed = 1
        mixed = "a"
        w = mixed[0]
        w(1)
        nothing = null
        nothing.value"#;
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = diagnostics(
        &workspace,
        &[
            DiagnosticKind::CallOfNonCallable,
            DiagnosticKind::IndexOfNonIndexable,
        ],
    );

    assert_eq!(
        reported_messages,
        [
            (
                DiagnosticKind::CallOfNonCallable,
                2,
                "Cannot call a value of type number.".to_owned()
            ),
            (
                DiagnosticKind::IndexOfNonIndexable,
                4,
                "Cannot index a value of type number.".to_owned()
            ),
            (
                DiagnosticKind::IndexOfNonIndexable,
                8,
                "Cannot index a value of type null.".to_owned()
            ),
            (
                DiagnosticKind::CallOfNonCallable,
                12,
                "Cannot call a value of type string.".to_owned()
            ),
        ]
    );
}

#[test]
fn should_report_values_annotations_do_not_accept() {
    let source = r#"// @param {string} name
        // @param {number} count
        // @returns {string}
        greet = function(name, count = "many")
          if count then return 1
          return name
        end function
        greet("a", 2)
        greet(1, 2)
        greet(null, [])
        either = "a"
        if rnd then either = 1
        greet(either)
        // @vtype Box
        // @function put
        //   @param {list} items
        // @define {Box}
        box = {}
        box.put({})
        box.put([])"#;
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = diagnostics(
        &workspace,
        &[
            DiagnosticKind::AnnotationSignatureMismatch,
            DiagnosticKind::CallSignatureMismatch,
        ],
    );

    assert_eq!(
        reported_messages,
        [
            (
                DiagnosticKind::AnnotationSignatureMismatch,
                4,
                "@param \"count\" expects number but is inferred as string.".to_owned()
            ),
            (
                DiagnosticKind::AnnotationSignatureMismatch,
                5,
                "@returns \"greet\" expects string but is inferred as number.".to_owned()
            ),
            (
                DiagnosticKind::CallSignatureMismatch,
                9,
                "Argument 1 expects string but got number.".to_owned()
            ),
            (
                DiagnosticKind::CallSignatureMismatch,
                10,
                "Argument 2 expects number but got list<unknown>.".to_owned()
            ),
            (
                DiagnosticKind::CallSignatureMismatch,
                19,
                "Argument 1 expects list<any> but got map.".to_owned()
            ),
        ]
    );
}

#[test]
fn should_report_arguments_of_another_declared_type() {
    let source = r#"// @vtype Output
        // @property {list} lines

        // @vtype Command
        // @extends Output
        // @property {string} session

        // @vtype Named
        // @property {string} session
        // @property {list} lines
        // @property {number} extra

        // @vtype Loose
        // @extends Output
        // @property {string} [session]

        // @type Computed
        // @property {list} lines
        Computed = {}
        Computed.session = function
          return "s"
        end function

        // @param {Command} command
        run = function(command)
        end function

        // @param {Computed} computed
        // @param {Output} output
        // @param {Command} command
        // @param {Named} named
        // @param {Loose} loose
        // @param {Output|Command} either
        calls = function(computed, output, command, named, loose, either)
          run(computed)
          run(output)
          run(command)
          run(named)
          run(loose)
          run(either)
          run({})
          run({"session": 1})
          run(null)
          show(output)
          show(command)
          show(loose)
        end function

        // @param {Loose} loose
        show = function(loose)
        end function"#;
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::CallSignatureMismatch);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[(36, "Argument 1 expects Command but got Output.")])
    );
}

#[test]
fn should_compare_the_members_of_declared_types_in_depth() {
    let source = r#"// @vtype Output
        // @property {list} lines

        // @vtype Command
        // @property {string} session

        // @vtype Box
        // @property {Command} item

        // @vtype SameBox
        // @property {Command} item

        // @vtype OutputBox
        // @property {Output} item

        // @vtype AnyBox
        // @property {any} item

        // @vtype Node
        // @property {Node} next
        // @property {Command} item

        // @vtype SameNode
        // @property {SameNode} next
        // @property {Command} item

        // @vtype OutputNode
        // @property {OutputNode} next
        // @property {Output} item

        // @param {Box} box
        open = function(box)
        end function

        // @param {Node} node
        walk = function(node)
        end function

        // @param {SameBox} same
        // @param {OutputBox} output
        // @param {AnyBox} unknown
        // @param {SameNode} same_node
        // @param {OutputNode} output_node
        calls = function(same, output, unknown, same_node, output_node)
          open(same)
          open(output)
          open(unknown)
          walk(same_node)
          walk(output_node)
        end function"#;
    let workspace = with_document(Dialect::MiniScript, source);

    assert_eq!(
        messages_of_kind(&workspace, DiagnosticKind::CallSignatureMismatch),
        to_owned_messages(&[
            (46, "Argument 1 expects Box but got OutputBox."),
            (49, "Argument 1 expects Node but got OutputNode."),
        ])
    );
}

#[test]
fn should_accept_a_function_for_a_member_only_if_its_call_gives_the_type() {
    for (function, is_accepted) in [
        ("function\n  return \"s\"", true),
        ("function(self)\n  return \"s\"", true),
        ("function(prefix = \"\")\n  return prefix + \"s\"", true),
        ("function\n  return missing(1)", true),
        ("function\n  return 1", false),
        ("function(prefix)\n  return prefix + \"s\"", false),
    ] {
        let source = format!(
            "// @vtype Command\n// @property {{string}} session\n\n// @type Computed\nComputed = {{}}\nComputed.session = {function}\nend function\n\n// @param {{Command}} command\nrun = function(command)\nend function\n\n// @param {{Computed}} computed\ncall = function(computed)\n  run(computed)\nend function\n"
        );
        let workspace = with_document(Dialect::MiniScript, &source);
        let messages = messages_of_kind(&workspace, DiagnosticKind::CallSignatureMismatch);

        assert_eq!(messages.is_empty(), is_accepted, "{function}: {messages:?}");
    }
}

#[test]
fn should_report_an_instance_of_another_declared_type() {
    for (value, is_accepted) in [
        ("new Output", false),
        ("new Command", true),
        ("new Child", true),
        ("new Plain", true),
        ("filled", true),
        ("computed", true),
        ("bare", false),
    ] {
        let source = format!(
            "// @type Output\n// @property {{list}} lines\nOutput = {{}}\n\n// @type Command\n// @property {{string}} session\nCommand = {{}}\nChild = new Command\nPlain = {{}}\nfilled = new Output\nfilled.session = \"s\"\ncomputed = new Output\ncomputed[missing(1)] = \"s\"\nbare = new Output\nbare.lines = []\n\n// @param {{Command}} command\nrun = function(command)\nend function\n\nrun({value})\n"
        );
        let workspace = with_document(Dialect::MiniScript, &source);
        let messages = messages_of_kind(&workspace, DiagnosticKind::CallSignatureMismatch);

        assert_eq!(messages.is_empty(), is_accepted, "{value}: {messages:?}");
    }
}

#[test]
fn should_make_annotation_mismatches_errors_by_default() {
    let kind = DiagnosticKind::AnnotationSignatureMismatch;

    let severity = kind.default_severity();

    assert_eq!(severity, Severity::Error);
}

#[test]
fn should_report_unused_and_shadowing_locals() {
    let source = r#"total = 0
        helper = function(used, unused, _ignored, self)
          kept = used
          dropped = 1
          dropped = 2
          total = kept
          _scratch = 3
          callback = function
          end function
          map = {}
          map.key = 1
          return kept
        end function"#;
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = diagnostics(
        &workspace,
        &[
            DiagnosticKind::UnusedLocal,
            DiagnosticKind::UnusedParameter,
            DiagnosticKind::Shadow,
        ],
    );

    assert_eq!(
        reported_messages,
        [
            (
                DiagnosticKind::UnusedParameter,
                2,
                "Unused parameter \"unused\"; name it \"_unused\" if callers need the parameter."
                    .to_owned()
            ),
            (
                DiagnosticKind::UnusedLocal,
                4,
                "Unused local \"dropped\".".to_owned()
            ),
            (
                DiagnosticKind::UnusedLocal,
                6,
                "Unused local \"total\".".to_owned()
            ),
            (
                DiagnosticKind::Shadow,
                6,
                "\"total\" shadows the variable from /main.src:1.".to_owned()
            ),
        ]
    );
}

#[test]
fn should_locate_an_outer_variable_defined_in_an_importing_file() {
    let provider = MemoryProvider::from_iter([
        ("/main.src", "import_code(\"/src/textures.src\")\ntotal = 0"),
        (
            "/src/textures.src",
            "render = function\n  total = 1\n  return total\nend function",
        ),
    ]);
    let workspace = load(Dialect::GreyScript, &provider, &["/main.src"]);

    let diagnostics = Analyzer::new(&workspace).diagnostics(&uri("/src/textures.src"));
    let messages = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::CrossFileShadow)
        .map(|diagnostic| diagnostic.message.as_str())
        .collect::<Vec<_>>();

    assert_eq!(
        messages,
        ["\"total\" shadows the variable from /main.src:2."]
    );
    assert!(
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.kind == DiagnosticKind::CrossFileShadow)
            .all(|diagnostic| diagnostic.severity == Severity::Hint)
    );
}

#[test]
fn should_not_report_shadowing_of_an_outer_loop_variable() {
    let provider = MemoryProvider::from_iter([
        (
            "/main.src",
            "import_code(\"/src/draw.src\")\nfor i in range(1, 3)\n  print(i)\nend for\ncount = 0\nfor count in [1]\nend for",
        ),
        (
            "/src/draw.src",
            "draw = function\n  i = 0\n  count = 1\n  return i + count\nend function",
        ),
    ]);
    let workspace = load(Dialect::GreyScript, &provider, &["/main.src"]);

    let diagnostics = Analyzer::new(&workspace).diagnostics(&uri("/src/draw.src"));
    let messages = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::CrossFileShadow)
        .map(|diagnostic| diagnostic.message.as_str())
        .collect::<Vec<_>>();

    assert_eq!(
        messages,
        ["\"count\" shadows the variable from /main.src:5."]
    );
}

#[test]
fn should_report_conditions_of_literals_as_constant() {
    let source = r#"if true then
        end if
        if 1 == 1 then
        else if "a" == "b" then
        end if
        if 1 < 2 < 3 then
        end if
        if not 0 then
        end if
        x = 1
        if x == 1 then
        end if
        if (1 == 1) and x then
        end if
        while true
          break
        end while
        if 1 == "1" then
        end if
        if 0.5 and 1 then
        end if"#;
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::ConstantCondition);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (1, "Constant condition is always true."),
            (3, "Constant condition is always true."),
            (4, "Constant condition is always false."),
            (6, "Constant condition is always true."),
            (8, "Constant condition is always true."),
            (18, "Constant condition is always false."),
        ])
    );
}

#[test]
fn should_warn_about_constant_conditions_by_default() {
    let kind = DiagnosticKind::ConstantCondition;

    let severity = kind.default_severity();

    assert_eq!(severity, Severity::Warning);
}

#[test]
fn should_report_assigning_a_variable_to_itself() {
    let source = r#"x = 1
        x = x
        f = function
          x = x
          z = 1
          z = z
        end function
        globals.x = x"#;
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::SelfAssignment);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (2, "\"x\" is assigned to itself."),
            (6, "\"z\" is assigned to itself.")
        ])
    );
}

#[test]
fn should_report_globals_read_before_assignment() {
    let source = r#"print a
        f = function
          print b
        end function
        a = 1
        b = 2
        while rnd
          if c then print c
          c = 1
        end while
        print d
        g = function
          globals.d = 1
        end function
        for i in [1]
        end for
        print i
        print e
        e = 1"#;
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::UseBeforeDefinition);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (1, "\"a\" is used before it is assigned."),
            (11, "\"d\" is used before it is assigned."),
            (18, "\"e\" is used before it is assigned.")
        ])
    );
}

#[test]
fn should_count_globals_assigned_by_a_call_or_on_some_path_as_defined() {
    let source =
        "set = function\n  globals.d = 1\nend function\nset\nprint d\nif rnd then e = 1\nprint e";
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::UseBeforeDefinition);

    assert_eq!(reported_messages, to_owned_messages(&[]));
}

#[test]
fn should_warn_about_assignments_replacing_native_functions() {
    let source = "print = function(x)\nend function\nname = \"x\"\nrun = function\n  globals.typeof = 1\nend function\nmine = 1";
    let workspace = with_document(Dialect::GreyScript, source);

    let reported_messages = diagnostics(&workspace, &[DiagnosticKind::NativeOverride]);

    assert_eq!(
        reported_messages,
        [
            (
                DiagnosticKind::NativeOverride,
                1,
                "Assignment to \"print\" replaces the native function of that name.".to_owned()
            ),
            (
                DiagnosticKind::NativeOverride,
                5,
                "Assignment to \"typeof\" replaces the native function of that name.".to_owned()
            ),
        ]
    );
    assert_eq!(
        severities(&workspace)
            .into_iter()
            .find(|&(kind, _)| kind == DiagnosticKind::NativeOverride)
            .map(|(_, severity)| severity),
        Some(Severity::Warning)
    );
}

#[test]
fn should_read_the_native_of_a_name_assigned_later() {
    let source = "print 1\nprint = 2";
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = diagnostics(
        &workspace,
        &[
            DiagnosticKind::UseBeforeDefinition,
            DiagnosticKind::CallOfNonCallable,
        ],
    );

    assert_eq!(reported_messages, []);
}

#[test]
fn should_report_isa_chains_leading_back_to_themselves() {
    let source = r#"Foo = {}
        Foo.__isa = Foo
        A = {}
        B = {}
        A.__isa = B
        B.__isa = A
        Bar = {}
        Bar = new Bar
        value = Foo.missing

        // @vtype First
        // @extends Second

        // @vtype Second
        // @extends First"#;
    let workspace = with_document(Dialect::MiniScript, source);

    let inheritance = messages_of_kind(&workspace, DiagnosticKind::CyclicInheritance);
    let definitions = messages_of_kind(&workspace, DiagnosticKind::CyclicTypeDefinition);

    assert_eq!(
        inheritance,
        to_owned_messages(&[
            (2, "Cyclic inheritance: Foo -> Foo."),
            (5, "Cyclic inheritance: A -> B -> A."),
        ])
    );
    assert_eq!(
        definitions,
        to_owned_messages(&[(11, "Cyclic type definition: First -> Second -> First.")])
    );
}

#[test]
fn should_report_imports_leading_back_to_the_document() {
    let provider = MemoryProvider::from_iter([
        (PATH, "#include \"lib.src\"\n#include \"other.src\""),
        ("/lib.src", "#include \"util.src\""),
        ("/util.src", "#include \"main.src\""),
        ("/other.src", "x = 1"),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &[PATH]);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::CyclicImport);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[(
            1,
            "Cyclic import: /main.src -> /lib.src -> /util.src -> /main.src."
        )])
    );
}

#[test]
fn should_make_cyclic_imports_errors_by_default() {
    let kind = DiagnosticKind::CyclicImport;

    let severity = kind.default_severity();

    assert_eq!(severity, Severity::Error);
}

#[test]
fn should_check_template_bounds_at_calls() {
    let workspace = with_document(Dialect::MiniScript, TEMPLATE_BOUNDS);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::TypeMismatch);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (
                8,
                "Type argument number does not satisfy constraint string for \"T\"."
            ),
            (
                15,
                "Type argument map does not satisfy constraint list<any> for \"T\"."
            ),
        ])
    );
}

#[test]
fn should_type_a_call_satisfying_a_template_bound() {
    let source = TEMPLATE_BOUNDS;

    let types = globals(Dialect::MiniScript, source, &["a"]);

    assert_eq!(types, ["string"]);
}

#[test]
fn should_warn_about_unused_parameters_and_locals() {
    let workspace = with_document(Dialect::MiniScript, IDLE_NAMES);

    let reported_messages = severities(&workspace);

    assert_eq!(
        reported_messages,
        [
            (DiagnosticKind::UnusedParameter, Severity::Warning),
            (DiagnosticKind::UnusedLocal, Severity::Warning),
        ]
    );
}

#[test]
fn should_override_severities_and_disable_kinds_by_options() {
    let workspace = with_document(Dialect::MiniScript, IDLE_NAMES);

    let mut options = DiagnosticOptions::default();

    options
        .severity_overrides
        .insert(DiagnosticKind::UnusedLocal, Severity::Hint);
    options
        .disabled_kinds
        .insert(DiagnosticKind::UnusedParameter);

    let reported_messages: Vec<_> = options
        .apply(Analyzer::new(&workspace).diagnostics(&uri(PATH)))
        .into_iter()
        .map(|diagnostic| (diagnostic.kind, diagnostic.severity))
        .collect();

    assert_eq!(
        reported_messages,
        [(DiagnosticKind::UnusedLocal, Severity::Hint)]
    );
}

#[test]
fn should_warn_about_import_code_that_grey_hack_reads_in_comments_and_strings() {
    let source = "import_code(\"/lib/a.src\")\n// import_code(\"/lib/b.src\")\n//import_code(\"/lib/c.src\")\ns = \"import_code(\"\"/x\"\")\"\nprint s // import_code(\"/lib/d.src\")";
    let workspace = with_document(Dialect::GreyScript, source);

    let reported_messages: Vec<u32> =
        messages_of_kind(&workspace, DiagnosticKind::IgnoredImportCode)
            .into_iter()
            .map(|(line, _)| line)
            .collect();

    assert_eq!(reported_messages, [2, 4, 5]);
}

#[test]
fn should_not_look_for_import_code_in_miniscript() {
    let source = "// import_code(\"/lib/b.src\")";
    let workspace = with_document(Dialect::MiniScript, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::IgnoredImportCode);

    assert!(reported_messages.is_empty());
}

#[test]
fn should_give_every_diagnostic_kind_its_own_code() {
    let kinds = DiagnosticKind::ALL;

    let read_kinds: Vec<Option<DiagnosticKind>> = kinds
        .iter()
        .map(|kind| DiagnosticKind::from_code(kind.code()))
        .collect();

    let expected: Vec<_> = kinds.iter().copied().map(Some).collect();

    assert_eq!(read_kinds, expected);
}

#[test]
fn should_report_members_a_map_of_the_script_never_has() {
    let source = "M = {\"a\": 1}
        M.f = function
          return self.b
        end function
        x = M.c
        y = M.a + M.len
        T = new {\"e\": 1}
        z = T.d + T.e";
    let workspace = with_document(Dialect::MiniScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(
        messages,
        to_owned_messages(&[
            (3, "Cannot find \"b\" in this map."),
            (5, "Cannot find \"c\" in this map."),
            (8, "Cannot find \"d\" in this map.")
        ])
    );
}

#[test]
fn should_report_api_types_used_as_values() {
    let source = "a = new shell
        shell.extra = 1
        b = missing";
    let workspace = with_document(Dialect::GreyScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnresolvedReference);

    assert_eq!(
        messages,
        to_owned_messages(&[
            (
                1,
                "\"shell\" is a type, not a value: it can't be extended or created with \"new\"."
            ),
            (
                2,
                "\"shell\" is a type, not a value: it can't be extended or created with \"new\"."
            ),
            (3, "Cannot find \"missing\".")
        ])
    );
}

#[test]
fn should_declare_variables_through_scope_values() {
    let source = "globals.G = globals
        G.first = \"x\"
        f = function()
            L = locals
            L.second = first
            return second
        end function
        print(first + f)
        H = G
        H.third = 1
        print(third)
        alias = globals
        alias = {}
        alias.fourth = 1
        print(fourth)";
    let workspace = with_document(Dialect::GreyScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnresolvedReference);

    assert_eq!(
        messages,
        to_owned_messages(&[(15, "Cannot find \"fourth\".")])
    );
}

#[test]
fn should_declare_variables_through_returned_outer_and_indexed_scopes() {
    let source = "getGlobals = function
            return globals
        end function
        container = {}
        container.G = getGlobals()
        container.G.fromReturn = 1
        topOuter = outer
        topOuter.fromOuter = 2
        container.G[\"indexed\"] = 3
        print(fromReturn + fromOuter + indexed)
        f = function
            localValue = \"before\"
            inner = function
                O = outer
                O.localValue = 4
            end function
            inner()
            return localValue
        end function
        result = f()";
    let workspace = with_document(Dialect::MiniScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnresolvedReference);

    assert_eq!(messages, to_owned_messages(&[]));
    assert_eq!(
        globals(
            Dialect::MiniScript,
            source,
            &["fromReturn", "fromOuter", "indexed", "result"]
        ),
        ["number", "number", "number", "number or string"]
    );
}

#[test]
fn should_assign_each_variant_of_a_scope_union() {
    let source = "G = globals
        other = {}
        if rnd then
            G = other
        end if
        G.unionValue = 1
        print(unionValue)
        print(G.unionValue)
        print(other.unionValue)";
    let workspace = with_document(Dialect::MiniScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnresolvedReference);

    assert_eq!(messages, to_owned_messages(&[]));
    assert_eq!(
        messages_of_kind(&workspace, DiagnosticKind::UnknownMember),
        to_owned_messages(&[])
    );
}

#[test]
fn should_report_assignments_to_scope_names() {
    let source = "globals = {}
        locals = {}
        outer = {}
        print(globals)
        print(locals)
        print(outer)";
    let workspace = with_document(Dialect::MiniScript, source);

    let scope_diagnostics = diagnostics(
        &workspace,
        &[
            DiagnosticKind::ScopeAssignment,
            DiagnosticKind::OuterAssignment,
        ],
    );

    assert_eq!(
        scope_diagnostics,
        vec![
            (
                DiagnosticKind::ScopeAssignment,
                1,
                "can't assign to globals".to_owned()
            ),
            (
                DiagnosticKind::ScopeAssignment,
                2,
                "can't assign to locals".to_owned()
            ),
            (
                DiagnosticKind::OuterAssignment,
                3,
                "Assigning \"outer\" stores a local variable, but reading \"outer\" still gives the enclosing scope.".to_owned()
            )
        ]
    );
    assert_eq!(
        messages_of_kind(&workspace, DiagnosticKind::UnresolvedReference),
        to_owned_messages(&[])
    );

    let diagnostic_severities = severities(&workspace);

    assert!(diagnostic_severities.contains(&(DiagnosticKind::ScopeAssignment, Severity::Error)));
    assert!(diagnostic_severities.contains(&(DiagnosticKind::OuterAssignment, Severity::Warning)));
}

#[test]
fn should_warn_about_unknown_methods_on_maps_with_dynamic_keys() {
    let source = "palette = {}\nkey = str(rnd)\npalette[key] = 1\nvalue = palette.get(key)\nvalue = palette[key]";
    let workspace = with_document(Dialect::GreyScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(
        messages,
        to_owned_messages(&[(
            4,
            "Map has no \"get\" method; use `map[key]` or the map API: `len`, `hasIndex`, `indexes`, `values`, `indexOf`, `remove`, `push`, `pop`, `replace`, `sum` and `shuffle`. A runtime key named \"get\" can still be indexed."
        )])
    );
}

#[test]
fn should_warn_about_unknown_members_of_strings_lists_and_numbers() {
    let source = "a = \"1.5\".to_float\nb = [1].foo\nc = (3).bar\ng = \"x\".uper\nstring.shout = function\n  return self.upper\nend function\nd = \"x\".shout\ne = \"x\".upper\nf = params[0].to_int";
    let workspace = with_document(Dialect::GreyScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(
        messages,
        to_owned_messages(&[
            (1, "Cannot find \"to_float\" in string values."),
            (2, "Cannot find \"foo\" in list values."),
            (3, "Cannot find \"bar\" in number values."),
            (
                4,
                "Cannot find \"uper\" in string values; did you mean `upper`?"
            ),
        ])
    );
}

#[test]
fn should_not_report_members_of_maps_with_unknown_keys() {
    let source = "computed = {}
        computed[str(rnd)] = 1
        a = computed.x
        map.extra = 1
        b = {}.extra
        opaque = {}
        callback = globals[\"handler\"]
        callback(opaque)
        c = opaque.x
        parent = globals[\"Parent\"]
        child = new parent
        d = child.x
        Token = {}
        Token.show = function
          return self.text
        end function
        token = new Token
        token.text = \"t\"";
    let workspace = with_document(Dialect::MiniScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(messages, to_owned_messages(&[]));
}

#[test]
fn should_report_unknown_members_of_a_declared_type_after_an_opaque_call() {
    let source = "// @type Box
// @extends map
// @property {string} ip
Box = {}
Box.ping = function
  return self.ip
end function
// @param {Box} box
// @param {function} callback
visit = function(box, callback)
  callback(box)
  return box.pingg
end function
visit(new Box, @print)";
    let workspace = with_document(Dialect::GreyScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(
        messages,
        to_owned_messages(&[(12, "Cannot find \"pingg\" in \"Box\"; did you mean `ping`?")])
    );
}

#[test]
fn should_find_the_members_of_both_maps_of_an_addition() {
    let source = "read = function(id)
  if id then return {\"ok\": true, \"id\": id}
  return {\"ok\": false}
end function
a = {\"error\": \"\"} + read(1)
a.error
a.ok
a.id
a.other";
    let workspace = with_document(Dialect::GreyScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(
        messages,
        to_owned_messages(&[(9, "Cannot find \"other\" in this map.")])
    );
}

#[test]
fn should_not_report_members_of_the_custom_object() {
    let source = "get_custom_object.a = 1\nx = get_custom_object.setElsewhere";
    let workspace = with_document(Dialect::GreyScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(messages, to_owned_messages(&[]));
}

#[test]
fn should_report_operators_whose_operand_types_never_work() {
    let source = "n = 1
        s = \"a\"
        l = [1]
        a = n - s
        b = l + n
        c = s * s
        d = -s
        e = null + n
        f = n < s
        g = n | s
        h = l * null
        i = (null * 2) + 1
        o = null
        if rnd then o = \"x\"
        fine = [n + null, s + n, n + s, l + l, l * 2, s - s, s - null, s < s, n == s, o + n, l + s]";
    let workspace = with_document(Dialect::Greybel, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::InvalidOperation);

    assert_eq!(
        messages,
        to_owned_messages(&[
            (4, "\"-\" on number and string always gives null."),
            (
                5,
                "\"+\" on list<number> and number raises a type mismatch."
            ),
            (6, "\"*\" on string and string raises a type mismatch."),
            (7, "\"-\" on string always gives null."),
            (8, "\"+\" on null and number always gives null."),
            (9, "\"<\" on number and string always gives null."),
            (10, "\"|\" on number and string always gives null."),
            (11, "\"*\" on list<number> and null raises a type mismatch."),
            (12, "\"*\" on null and number always gives null.")
        ])
    );
}

#[test]
fn should_not_report_operators_on_values_of_unknown_type() {
    let source = "f = function(x)\n  return x - 1\nend function\nu = nope - \"a\"\nm = {}\nv = m.missing * \"a\"";
    let workspace = with_document(Dialect::MiniScript, source);

    let messages = messages_of_kind(&workspace, DiagnosticKind::InvalidOperation);

    assert_eq!(messages, to_owned_messages(&[]));
}

#[test]
fn should_report_uses_of_deprecated_functions() {
    let source = r#"// Adds two numbers.
        // @deprecated Use add instead.
        //   It is removed in 2.0.
        sum = function(a, b)
          return a + b
        end function
        x = sum(1, 2)
        y = @sum
        M = {}
        // @deprecated
        M.old = function
        end function
        M.old
        M.old = 1"#;
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::DeprecatedUse);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (
                7,
                "\"sum\" is deprecated. Use add instead.\nIt is removed in 2.0."
            ),
            (
                8,
                "\"sum\" is deprecated. Use add instead.\nIt is removed in 2.0."
            ),
            (13, "\"old\" is deprecated."),
        ])
    );
}

#[test]
fn should_report_assignments_to_constants_and_second_declarations() {
    let source = r#"let count = 0
        const LIMIT = 10
        LIMIT = 11
        LIMIT += 1
        let count = 2
        globals.LIMIT = 3
        f = function(a)
          let LIMIT = a
          return LIMIT
        end function"#;
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = diagnostics(
        &workspace,
        &[
            DiagnosticKind::ConstAssignment,
            DiagnosticKind::DuplicateDeclaration,
        ],
    );

    assert_eq!(
        reported_messages,
        [
            (
                DiagnosticKind::ConstAssignment,
                3,
                "\"LIMIT\" is a constant; it can't be assigned again.".to_owned()
            ),
            (
                DiagnosticKind::ConstAssignment,
                4,
                "\"LIMIT\" is a constant; it can't be assigned again.".to_owned()
            ),
            (
                DiagnosticKind::DuplicateDeclaration,
                5,
                "\"count\" is already declared; remove \"let\" here.".to_owned()
            ),
            (
                DiagnosticKind::ConstAssignment,
                6,
                "\"LIMIT\" is a constant; it can't be assigned again.".to_owned()
            ),
        ]
    );
}

#[test]
fn should_report_assignments_that_create_variables_without_let_when_enabled() {
    let source = r#"x = 1
        x = 2
        let y = 1
        y = 2
        f = function(a)
          b = a
          a = 2
          for i in [1]
            i = 3
          end for
        end function"#;
    let workspace = with_document(Dialect::Greybel, source);
    let all = Analyzer::new(&workspace).all_diagnostics(&uri(PATH));
    let enabled_options = DiagnosticOptions {
        severity_overrides: [(DiagnosticKind::MissingLet, Severity::Warning)]
            .into_iter()
            .collect(),
        ..DiagnosticOptions::default()
    };

    let reported_messages: Vec<(u32, String)> = all
        .iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::MissingLet)
        .map(|diagnostic| (diagnostic.range.start.line, diagnostic.message.clone()))
        .collect();
    let by_default = DiagnosticOptions::default()
        .apply(all.clone())
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::MissingLet)
        .count();
    let when_enabled = enabled_options
        .apply(all)
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::MissingLet)
        .count();

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (1, "\"x\" is assigned without \"let\" or \"const\"."),
            (5, "\"f\" is assigned without \"let\" or \"const\"."),
            (6, "\"b\" is assigned without \"let\" or \"const\"."),
        ])
    );
    assert_eq!((by_default, when_enabled), (0, 3));
}

#[test]
fn should_take_let_before_destructuring_and_skip_its_temporaries() {
    let source = "let [a, [b]] = [1, [2]]\nprint a + b";
    let workspace = with_document(Dialect::Greybel, source);

    let missing_messages: Vec<String> = Analyzer::new(&workspace)
        .all_diagnostics(&uri(PATH))
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::MissingLet)
        .map(|diagnostic| diagnostic.message)
        .collect();

    assert_eq!(missing_messages, Vec::<String>::new());
}

#[test]
fn should_report_nothing_for_links_after_a_null_optional_base() {
    let source = "none = null\na = none?.x.y\nb = none?.[0].z\nc = none?.run(1).w\nprint [a, b, c]";
    let workspace = with_document(Dialect::Greybel, source);

    let messages = crate::support::workspace::message_texts(&workspace, PATH);

    assert_eq!(messages, Vec::<String>::new());
}

#[test]
fn should_report_private_members_outside_the_methods_of_their_class() {
    let source = "class Dog\n  private tricks = []\n  learn(trick)\n    self.tricks.push(trick)\n    inner = function\n      return self.tricks\n    end function\n  end function\nend class\nclass Puppy extends Dog\n  show()\n    return self.tricks\n  end function\nend class\nrex = Dog.create\nprint rex.tricks\nrex.tricks = []\nprint Dog.tricks";
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::PrivateMember);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (16, "\"tricks\" is private to \"Dog\"."),
            (17, "\"tricks\" is private to \"Dog\"."),
            (18, "\"tricks\" is private to \"Dog\"."),
        ])
    );
}

#[test]
fn should_report_members_an_implemented_type_has_but_the_class_has_not() {
    let source = "// @type Pet\n// @property {string} name\n// @property {number} age\n// @property {string} sound\nPet = {}\nclass Dog implements Pet\n  name = \"rex\"\n  age = \"old\"\nend class\nclass Cat implements Pet, Missing\n  name = \"tom\"\n  age = 2\n  sound = \"meow\"\nend class";
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::MissingImplementation);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (6, "\"age\" is string in \"Dog\" but number in \"Pet\"."),
            (6, "\"Dog\" implements \"Pet\" but has no \"sound\"."),
            (10, "Cannot find the type \"Missing\"."),
        ])
    );
}

#[test]
fn should_report_implicit_any_only_when_enabled() {
    let source = "// @param {number} count\nf = function(count, name, size = 1, typed: string)\n  return unknownValue\nend function\nx = unknownValue\nlet y: number = unknownValue\ng = function(): any\n  return 1\nend function";
    let workspace = with_document(Dialect::Greybel, source);
    let all = Analyzer::new(&workspace).all_diagnostics(&uri(PATH));

    let reported_messages: Vec<(u32, String)> = all
        .iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::ImplicitAny)
        .map(|diagnostic| (diagnostic.range.start.line, diagnostic.message.clone()))
        .collect();
    let by_default = DiagnosticOptions::default()
        .apply(all)
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::ImplicitAny)
        .count();

    assert_eq!(
        reported_messages,
        [
            (2, "The return type is implicitly any.".to_owned()),
            (2, "The type of \"name\" is implicitly any.".to_owned()),
            (5, "The type of \"x\" is implicitly any.".to_owned()),
        ]
    );
    assert_eq!(by_default, 0);
}

#[test]
fn should_report_assignments_of_const_enum_entries() {
    let source = "const enum Port\n  Ssh = 22\nend enum\nenum Mode\n  Read\nend enum\nPort.Ssh = 2\nMode.Read = 1\nx = Port.Ssh";
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::ConstAssignment);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[(7, "Cannot assign to const enum entry \"Port.Ssh\".")])
    );
}

#[test]
fn should_report_optional_members_read_without_has_index() {
    let source = "type Options extends map\n  name: string\n  timeout?: number\nend type\nf = function(o: Options)\n  a = o.name\n  b = o.timeout\n  if o.hasIndex(\"timeout\") then c = o.timeout\n  d = o.hasIndex(\"timeout\") and o.timeout > 1\n  o.timeout = 3\n  e = o.timeout\nend function";
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::OptionalMember);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[(
            7,
            "\"timeout\" is optional; check hasIndex(\"timeout\") before reading it."
        )])
    );
}

#[test]
fn should_not_report_the_return_of_a_constructor_that_ends_with_exit() {
    let source = "class Dog\n  constructor(name)\n    if name == \"\" then return\n    exit(\"no\")\n  end function\nend class\nd = Dog.create(\"a\")";
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::DeadCodeAfterTerminator);

    assert_eq!(reported_messages, to_owned_messages(&[]));
}

#[test]
fn should_report_case_values_the_subject_never_equals() {
    let source = "f = function(p: \"tcp\"|\"udp\", n: number)\n  switch p\n    case \"tcp\", \"tpc\"\n      print 1\n    else\n      print 2\n  end switch\n  switch n\n    case 1, \"one\"\n      print 3\n  end switch\nend function";
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::ImpossibleCase);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (
                3,
                "The switch subject is \"tcp\" or \"udp\", so this case never matches."
            ),
            (
                9,
                "The switch subject is number, so this case never matches."
            ),
        ])
    );
}

#[test]
fn should_widen_a_list_assigned_through_a_computed_key() {
    let source = r#"Frames = {}
add = function(fr, frame, r, name)
  if not fr.hasIndex(frame) then fr[frame] = [null, null, null]
  fr[frame][r] = [name, false]
end function
Frames.a = {}
add(Frames.a, "A", 1, "x")
show = function(p, f, r)
  e = Frames[p][f][r]
  return e[0]
end function
print(show("a", "A", 1))"#;
    let workspace = with_document(Dialect::GreyScript, source);

    let reported_messages = diagnostics(&workspace, &[DiagnosticKind::IndexOfNonIndexable]);

    assert_eq!(reported_messages, []);
}

#[test]
fn should_report_members_a_declared_type_does_not_have() {
    let source = "type Base\n  a: number\nend type\ntype Sub extends Base\n  b: number\n  size: number\nend type\nf = function(s: Sub)\n  print s.a + s.b + s.added\n  print s.sise\n  print s.hasIndex(\"a\") + s.len\nend function\nlet x: Sub = {\"a\": 1, \"b\": 2, \"size\": 3}\nx.added = 4";
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[(10, "Cannot find \"sise\" in \"Sub\"; did you mean `size`?")])
    );
}

#[test]
fn should_report_members_missing_from_declared_types_that_extend_map_and_generic_types() {
    let source = "type Options extends map\n  name: string\nend type\ntype Pair<V>\n  first: V\nend type\nf = function(o: Options, p: Pair<number>)\n  print o.nme\n  print p.second\nend function";
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (
                8,
                "Cannot find \"nme\" in \"Options\"; did you mean `name`?"
            ),
            (9, "Cannot find \"second\" in \"Pair\".")
        ])
    );
}

#[test]
fn should_not_report_members_of_declared_types_with_open_keys() {
    let source = "type Table extends map<string, number>\n  size: number\nend type\ntype Point\n  x: number\nend type\nf = function(t: Table, p: Point|map)\n  print t.anything\n  print p.anything\nend function";
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::UnknownMember);

    assert_eq!(reported_messages, to_owned_messages(&[]));
}

#[test]
fn should_accept_omitted_and_null_optional_method_parameters() {
    let source = "type Store\n  put(id: number, count?: number): null\nend type\nlet s: Store = {}\ns.put(1)\ns.put(1, null)\ns.put(1, 2)\ns.put(1, \"two\")\napply = function(g: (item: string, count?: number) => null)\n  g(\"a\")\n  g(\"a\", \"b\")\nend function";
    let workspace = with_document(Dialect::Greybel, source);

    let reported_messages = messages_of_kind(&workspace, DiagnosticKind::CallSignatureMismatch);

    assert_eq!(
        reported_messages,
        to_owned_messages(&[
            (8, "Argument 2 expects null or number but got string."),
            (11, "Argument 2 expects null or number but got string.")
        ])
    );
}

#[test]
fn should_report_a_local_of_a_function_two_levels_up() {
    let workspace = load(Dialect::Greybel, &with_module_scope(), &["/counter.src"]);

    let reports: Vec<_> = Analyzer::new(&workspace)
        .diagnostics(&uri("/counter.src"))
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::UnreachableLocal)
        .map(|diagnostic| {
            (
                diagnostic.severity,
                diagnostic.range.start.line,
                diagnostic.message,
            )
        })
        .collect();

    assert_eq!(
        reports,
        [(
            Severity::Error,
            5,
            "\"count\" is a local of \"make_counter\"; a function sees its own locals, the locals of the function that defined it and globals.".to_owned()
        )]
    );
}

#[test]
fn should_report_module_top_level_names_read_from_nested_functions() {
    let workspace = load(Dialect::Greybel, &with_module_scope(), &["/main.src"]);

    let library_reads = module_reads(&workspace, "/lib.src");
    let kinds_and_lines: Vec<_> = library_reads
        .iter()
        .map(|(kind, severity, line, message)| {
            (
                *kind,
                *severity,
                *line,
                message.split(';').next().unwrap_or_default(),
            )
        })
        .collect();

    assert_eq!(
        kinds_and_lines,
        [
            (
                DiagnosticKind::ModuleGlobalRead,
                Severity::Warning,
                7,
                "\"label\" is a top-level name of this module, but here it reads the global \"label\" of the entry file"
            ),
            (
                DiagnosticKind::ModuleTopLevelRead,
                Severity::Error,
                7,
                "\"shared\" is a top-level name of this module"
            ),
            (
                DiagnosticKind::ModuleTopLevelRead,
                Severity::Error,
                7,
                "\"LIMIT\" is a top-level name of this module"
            ),
            (
                DiagnosticKind::ModuleGlobalRead,
                Severity::Warning,
                9,
                "\"label\" is a top-level name of this module, but here it reads the global \"label\" of the entry file"
            ),
            (
                DiagnosticKind::ModuleTopLevelRead,
                Severity::Error,
                9,
                "\"shared\" is a top-level name of this module"
            ),
        ]
    );
    assert_eq!(
        library_reads[3].3,
        "\"label\" is a top-level name of this module, but here it reads the global \"label\" of the entry file; Greybel wraps every imported module in a function, so a function nested inside \"progress\" only sees its own locals, the locals of \"progress\" and globals. It breaks when the entry file no longer assigns \"label\" or assigns something else to it. Read \"label\" in \"create\" and pass it on, or assign it to globals (globals.label = label)."
    );
    assert_eq!(
        module_reads(&workspace, "/parts.src"),
        [(
            DiagnosticKind::ModuleTopLevelRead,
            Severity::Error,
            4,
            "\"part_label\" is a top-level name of this module; Greybel wraps every imported module in a function, so a function nested inside \"describe\" only sees its own locals, the locals of \"describe\" and globals. Read \"part_label\" in \"describe\" and pass it on, or assign it to globals (globals.part_label = part_label).".to_owned()
        )]
    );
    assert_eq!(kinds(&workspace, "/main.src"), []);
}

#[test]
fn should_not_report_top_level_names_of_an_entry_file_that_nobody_imports() {
    let workspace = load(Dialect::Greybel, &with_module_scope(), &["/lib.src"]);

    assert_eq!(kinds(&workspace, "/lib.src"), []);
    assert_eq!(kinds(&workspace, "/parts.src"), []);
}

#[test]
fn should_report_module_top_level_names_of_an_entry_file_that_is_also_imported() {
    let workspace = load(
        Dialect::Greybel,
        &with_module_scope(),
        &["/main.src", "/lib.src"],
    );

    let messages: Vec<String> = Analyzer::new(&workspace)
        .all_program_diagnostics(&uri("/lib.src"), &[uri("/main.src"), uri("/lib.src")])
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::ModuleTopLevelRead)
        .map(|diagnostic| diagnostic.message)
        .collect();

    assert_eq!(messages.len(), 3);
    assert!(
        messages
            .iter()
            .all(|message| message.ends_with("(when run from /main.src)"))
    );
}

const EXPORT_MESSAGE: &str = "\"export\" only works in a module loaded with #import; here it runs in the main program, which has no \"module\".";

#[test]
fn should_report_export_in_an_entry_file() {
    let workspace = load(Dialect::Greybel, &with_exports(), &["/entry.src"]);

    assert_eq!(
        export_reports(Analyzer::new(&workspace).diagnostics(&uri("/entry.src"))),
        [(Severity::Error, 1, 1, 7, EXPORT_MESSAGE.to_owned())]
    );
}

#[test]
fn should_report_export_in_a_file_the_entry_includes_and_not_in_modules() {
    let workspace = load(Dialect::Greybel, &with_exports(), &["/main.src"]);
    let analyzer = Analyzer::new(&workspace);

    assert_eq!(
        export_reports(analyzer.diagnostics(&uri("/part.src"))),
        [(Severity::Error, 2, 1, 7, EXPORT_MESSAGE.to_owned())]
    );
    assert_eq!(export_reports(analyzer.diagnostics(&uri("/lib.src"))), []);
    assert_eq!(
        export_reports(analyzer.diagnostics(&uri("/lib_part.src"))),
        []
    );
}

#[test]
fn should_report_export_in_an_entry_file_that_is_also_imported() {
    let workspace = load(
        Dialect::Greybel,
        &with_exports(),
        &["/main.src", "/lib.src"],
    );
    let programs = [uri("/main.src"), uri("/lib.src")];
    let reports: Vec<(u32, String)> = export_reports(
        Analyzer::new(&workspace).all_program_diagnostics(&uri("/lib.src"), &programs),
    )
    .into_iter()
    .map(|(_, line, _, _, message)| (line, message))
    .collect();
    let message = format!("{EXPORT_MESSAGE} (when run from /lib.src)");

    assert_eq!(reports, [(2, message.clone()), (3, message)]);
}

#[test]
fn should_report_super_constructor_calls_the_fields_of_a_class_would_not_follow() {
    let source = "class Base\n  kind = \"base\"\nend class\nclass Child extends Base\n  kind = \"child\"\n  constructor(x)\n    if x then super.constructor\n    super.constructor\n    super.constructor\n  end function\nend class\nclass Shared extends Base\n  static kind = \"shared\"\n  constructor(x)\n    if x then super.constructor\n  end function\nend class";
    let workspace = with_document(Dialect::Greybel, source);
    let message = "in a class with instance fields, call 'super.constructor' once, as a statement of the constructor; the fields are assigned after that call";

    assert_eq!(
        messages_of_kind(&workspace, DiagnosticKind::Syntax),
        to_owned_messages(&[(7, message), (9, message)])
    );
}

#[test]
fn should_accept_a_generic_subtype_extending_its_type_parameter_as_an_argument() {
    let source = r#"// @vtype Command
        // @property {string} session

        // @vtype Wrapper<T>
        // @extends T
        // @property {number} id

        // @param {Command} command
        run = function(command)
        end function

        // @param {Wrapper<Command>} wrapped
        go = function(wrapped)
          run(wrapped)
        end function

        // @template T extends Command
        // @param {Wrapper<T>} wrapped
        forward = function(wrapped)
          run(wrapped)
        end function"#;
    let workspace = with_document(Dialect::MiniScript, source);

    assert_eq!(
        messages_of_kind(&workspace, DiagnosticKind::InvalidAnnotation),
        []
    );
    assert_eq!(
        messages_of_kind(&workspace, DiagnosticKind::CallSignatureMismatch),
        []
    );
}

#[test]
fn should_report_a_generic_argument_only_if_its_parent_is_another_type() {
    let source = r#"// @vtype Output
        // @property {list} lines

        // @vtype Command
        // @property {string} session

        // @vtype Wrapper<T>
        // @extends T
        // @property {number} id

        // @vtype Box<T>
        // @property {T} item

        // @vtype Named
        // @property {string} session

        // @param {Command} command
        run = function(command)
        end function

        // @param {Wrapper<Command>} wrapped
        unwrap = function(wrapped)
        end function

        // @template T extends Output
        // @template N extends Named
        // @template F
        // @param {Wrapper<Output>} output
        // @param {Wrapper<Wrapper<Command>>} twice
        // @param {Wrapper<T>} bound
        // @param {Wrapper<N>} named
        // @param {Wrapper<F>} free
        // @param {Wrapper<any>} unknown
        // @param {Box<Command>} box
        // @param {Command} command
        calls = function(output, twice, bound, named, free, unknown, box, command)
          run(output)
          run(twice)
          run(bound)
          run(named)
          run(free)
          run(unknown)
          run(box)
          unwrap(output)
          unwrap(command)
        end function"#;
    let workspace = with_document(Dialect::MiniScript, source);
    let lines: Vec<u32> = messages_of_kind(&workspace, DiagnosticKind::CallSignatureMismatch)
        .into_iter()
        .map(|(line, _)| line)
        .collect();

    assert_eq!(lines, [37, 39, 43, 44, 45]);
}

#[test]
fn should_compare_the_type_arguments_of_a_generic_argument() {
    for (parameter, argument, is_accepted) in [
        ("Box<string>", "Box<string>", true),
        ("Box<string>", "Box<number>", false),
        ("Box<string>", "Box<any>", true),
        ("Box<string>", "Box", true),
        ("Box", "Box<number>", true),
        ("Box<Output>", "Box<Command>", true),
        ("Box<Command>", "Box<Output>", false),
        ("Box<number>", "NumberBox", true),
        ("Box<string>", "NumberBox", false),
        ("Option<string>", "Option<string>", true),
        ("Option<string>", "Option<number>", false),
        ("Option<string>", "Output", true),
    ] {
        let source = format!(
            "// @vtype Output\n// @property {{list}} lines\n\n// @vtype Command\n// @extends Output\n// @property {{string}} session\n\n// @vtype Box<T>\n// @property {{T}} item\n\n// @vtype NumberBox\n// @extends Box<number>\n\n// @vtype Option<T>\n// @property {{T}} [item]\n\n// @param {{{parameter}}} value\nopen = function(value)\nend function\n\n// @param {{{argument}}} value\ncall = function(value)\n  open(value)\nend function\n"
        );
        let workspace = with_document(Dialect::MiniScript, &source);
        let messages = messages_of_kind(&workspace, DiagnosticKind::CallSignatureMismatch);

        assert_eq!(
            messages.is_empty(),
            is_accepted,
            "{argument} for {parameter}: {messages:?}"
        );
    }
}

#[test]
fn should_not_accept_a_type_because_of_one_that_is_refused_later() {
    // The member that differs is in the one or the other of two types that refer to each other.
    for (parent_name, child_name) in [("list", "string"), ("string", "list")] {
        let source = format!(
            "// @vtype Parent\n// @property {{Child}} child\n// @property {{string}} name\n\n// @vtype Child\n// @property {{Parent}} parent\n// @property {{string}} name\n\n// @vtype OtherParent\n// @property {{OtherChild}} child\n// @property {{{parent_name}}} name\n\n// @vtype OtherChild\n// @property {{OtherParent}} parent\n// @property {{{child_name}}} name\n\n// @param {{Parent|Child}} node\nvisit = function(node)\nend function\n\n// @param {{OtherParent|OtherChild}} node\ncall = function(node)\n  visit(node)\nend function\n"
        );
        let workspace = with_document(Dialect::MiniScript, &source);

        assert_eq!(
            messages_of_kind(&workspace, DiagnosticKind::CallSignatureMismatch).len(),
            1,
            "{parent_name}, {child_name}"
        );
    }
}

#[test]
fn should_report_a_declared_type_that_does_not_satisfy_a_template_bound() {
    let source = r#"// @vtype Output
        // @property {list} lines

        // @vtype Command
        // @extends Output
        // @property {string} session

        // @vtype Named
        // @property {string} session
        // @property {list} lines

        // @template T extends Command
        // @param {T} command
        // @returns {T}
        run = function(command)
          return command
        end function

        // @param {Output} output
        // @param {Command} command
        // @param {Named} named
        calls = function(output, command, named)
          run(output)
          run(command)
          run(named)
          run({})
        end function"#;
    let workspace = with_document(Dialect::MiniScript, source);

    assert_eq!(
        messages_of_kind(&workspace, DiagnosticKind::TypeMismatch),
        to_owned_messages(&[(
            23,
            "Type argument Output does not satisfy constraint Command for \"T\"."
        )])
    );
}
