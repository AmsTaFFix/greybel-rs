use std::sync::atomic::{AtomicUsize, Ordering};

use greybel_core::Position;
use greybel_documents::{PathResolution, Uri};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_test_support::future::block_on;
use greybel_type_analyzer::{
    Analyzer, CompletionItemKind, DiagnosticCache, DiagnosticKind, Dialect, Location, RootKind,
};

use crate::support::features::completion_labels;
use crate::support::workspace::{
    Executions, IMPORT_PREFIX, INCLUDE_PREFIX, LOG, LOG_SOURCE, MAIN, MAIN_SOURCE, MATH, TOOL,
    TOOL_SOURCE, TYPE_INCLUDE_PREFIX, UTIL, UTIL_SOURCE, analyze_all, build_project,
    describe_places, file_completions, find_position, include_actions, kinds, kinds_and_messages,
    labels, load, load_entries, load_project, message_texts, reference_places, renamed_files,
    sort_files, type_in_tool, with_barrels, with_created_include, with_cross_folder_exports,
    with_edits, with_extra_include, with_import_above_project, with_loop_include,
    with_missing_include, with_multiple_entries, with_opened_include, with_restored_log,
    with_root_include, with_single_analysis, without_extra_include, without_log, workspace_edits,
    workspace_symbols,
};
use crate::support::{globals_in, new_workspace, uri};

#[test]
fn should_type_every_entry_through_its_whole_chain() {
    let workspace = load_project();

    let main = globals_in(&workspace, MAIN, &["total", "label", "level"]);
    let tool = globals_in(&workspace, TOOL, &["name", "level"]);
    let util = globals_in(&workspace, UTIL, &["describe", "level"]);
    let math = Analyzer::new(&workspace).analysis(&uri(MATH));
    let log = Analyzer::new(&workspace).analysis(&uri(LOG));

    assert_eq!(main, ["number", "string", "number"]);
    assert_eq!(tool, ["string", "number"]);
    assert_eq!(util, ["function(value: number): string", "number"]);
    assert!(math.is_some());
    assert!(log.is_some());
}

#[test]
fn should_report_nothing_in_any_file_of_the_workspace() {
    let workspace = load_project();

    let reports: Vec<_> = [MAIN, TOOL, UTIL, MATH, LOG]
        .into_iter()
        .map(|path| (path, kinds_and_messages(&workspace, path)))
        .collect();

    for (path, messages) in reports {
        assert_eq!(messages, [], "{path}");
    }
}

#[test]
fn should_load_asynchronously_like_synchronously() {
    let provider = build_project();
    let mut asynchronous = new_workspace(Dialect::Greybel);
    let sync = load_project();
    let cases = [
        (MAIN, &["total", "label", "items", "names", "picked"][..]),
        (TOOL, &["name", "level"][..]),
    ];

    for entry in [MAIN, TOOL] {
        block_on(asynchronous.load_async(&uri(entry), &provider)).expect("loads");
    }

    let results: Vec<_> = cases
        .iter()
        .map(|(path, names)| {
            (
                globals_in(&asynchronous, path, names),
                globals_in(&sync, path, names),
            )
        })
        .collect();

    for (asynchronous, synchronous) in results {
        assert_eq!(asynchronous, synchronous);
    }
}

#[test]
fn should_define_a_library_reached_twice_once() {
    let workspace = load_project();

    let locations =
        Analyzer::new(&workspace).definition(&uri(MAIN), find_position(MAIN_SOURCE, "describe", 0));

    let places: Vec<(&str, Position)> = locations
        .iter()
        .map(|location| (location.uri.path(), location.range.start))
        .collect();

    assert_eq!(places, [(UTIL, find_position(UTIL_SOURCE, "describe", 0))]);
}

#[test]
fn should_keep_diagnostics_with_their_document() {
    let provider = MemoryProvider::from_iter([
        (MAIN, "#include \"lib/util.src\"\nx = helper\n"),
        (UTIL, "helper = 1\nprint undefinedName\n"),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &[MAIN]);

    let main = kinds_and_messages(&workspace, MAIN);
    let util = kinds_and_messages(&workspace, UTIL);

    assert_eq!(main, []);
    assert_eq!(
        util,
        [(
            DiagnosticKind::UnresolvedReference,
            "Cannot find \"undefinedName\".".to_owned()
        )]
    );
}

#[test]
fn should_find_every_reference_from_the_definition() {
    let workspace = load_project();
    let expected = describe_places();

    let places = reference_places(&workspace, UTIL, find_position(UTIL_SOURCE, "describe", 0));

    assert_eq!(places, expected, "references from {UTIL}");
}

#[test]
fn should_rename_every_use_from_the_definition() {
    let workspace = load_project();

    let edited_files = renamed_files(
        &workspace,
        UTIL,
        find_position(UTIL_SOURCE, "describe", 0),
        "format",
    );

    assert_eq!(
        edited_files,
        sort_files(vec![MAIN, TOOL, UTIL]),
        "rename from {UTIL}"
    );
}

#[test]
fn should_rename_a_name_defined_two_includes_away() {
    let workspace = load_project();

    let edited_files = renamed_files(
        &workspace,
        LOG,
        find_position(LOG_SOURCE, "note", 0),
        "trace",
    );

    assert_eq!(edited_files, sort_files(vec![LOG, UTIL, MAIN]));
}

#[test]
fn should_find_every_reference_from_a_use() {
    let workspace = load_project();
    let expected = describe_places();

    let from_main = reference_places(&workspace, MAIN, find_position(MAIN_SOURCE, "describe", 0));
    let from_tool = reference_places(&workspace, TOOL, find_position(TOOL_SOURCE, "describe", 0));

    assert_eq!(from_main, expected, "references from {MAIN}");
    assert_eq!(from_tool, expected, "references from {TOOL}");
}

#[test]
fn should_rename_every_use_from_a_use() {
    let workspace = load_project();

    let from_main = renamed_files(
        &workspace,
        MAIN,
        find_position(MAIN_SOURCE, "describe", 0),
        "format",
    );
    let from_tool = renamed_files(
        &workspace,
        TOOL,
        find_position(TOOL_SOURCE, "describe", 0),
        "format",
    );

    assert_eq!(
        from_main,
        sort_files(vec![MAIN, TOOL, UTIL]),
        "rename from {MAIN}"
    );
    assert_eq!(
        from_tool,
        sort_files(vec![MAIN, TOOL, UTIL]),
        "rename from {TOOL}"
    );
}

#[test]
fn should_hover_a_function_of_another_file() {
    let workspace = load_project();

    let hover =
        Analyzer::new(&workspace).hover(&uri(MAIN), find_position(MAIN_SOURCE, "describe", 0));

    let hover = hover.expect("a hover");

    assert!(hover.text.contains("value: number"), "{}", hover.text);

    let documentation = hover.documentation.expect("documented");

    assert_eq!(
        documentation.description.as_deref(),
        Some("Formats a value.")
    );
}

#[test]
fn should_hover_a_declaration_from_one_of_its_two_programs() {
    let (mut workspace, executions) = Executions::create_workspace();

    load_entries(&mut workspace, &build_project());

    let hover = Analyzer::new(&workspace)
        .hover(&uri(UTIL), find_position(UTIL_SOURCE, "describe", 0))
        .expect("a hover");
    let execution_log = executions.take(&workspace);

    assert!(hover.text.contains("value"), "{}", hover.text);
    assert_eq!(
        execution_log.files("analysis"),
        [UTIL, MAIN],
        "hover on the declaration reads its own file and one of its two programs, not both"
    );
}

#[test]
fn should_complete_inside_a_declaration_from_one_of_its_two_programs() {
    let (mut workspace, executions) = Executions::create_workspace();

    load_entries(&mut workspace, &build_project());

    let call = find_position(UTIL_SOURCE, "  note(", 0);
    let position = Position::new(
        call.line,
        call.character
            + u32::try_from("  note(".len()).expect("value fits the target integer type"),
    );

    let labels = completion_labels(&workspace, UTIL, position);
    let execution_log = executions.take(&workspace);

    assert!(!labels.is_empty(), "{labels:?}");
    assert_eq!(
        execution_log.files("analysis"),
        [UTIL, MAIN],
        "completion inside the declaration reads its own file and one of its two programs, not both"
    );
}

#[test]
fn should_help_with_the_signature_of_another_files_function() {
    let workspace = load_project();
    let call = find_position(MAIN_SOURCE, "describe(", 0);
    let inside = Position::new(
        call.line,
        call.character
            + u32::try_from("describe(".len()).expect("value fits the target integer type"),
    );

    let help = Analyzer::new(&workspace).signature_help(&uri(MAIN), inside);

    let [help] = help.as_slice() else {
        panic!("one signature: {help:?}");
    };

    assert!(help.label.contains("value: number"), "{}", help.label);
    assert_eq!(help.active_parameter, 0);
}

#[test]
fn should_list_outgoing_calls_from_one_of_its_two_programs() {
    let (mut workspace, executions) = Executions::create_workspace();

    load_entries(&mut workspace, &build_project());

    let calls = Analyzer::new(&workspace)
        .outgoing_calls(&uri(UTIL), find_position(UTIL_SOURCE, "describe", 0));
    let execution_log = executions.take(&workspace);

    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(
        execution_log.files("analysis"),
        [UTIL, MAIN],
        "outgoing calls from the declaration read its own file and one of its two programs, not both"
    );
}

#[test]
fn should_help_with_the_signature_of_a_call_from_one_of_its_two_programs() {
    let (mut workspace, executions) = Executions::create_workspace();

    load_entries(&mut workspace, &build_project());

    let call = find_position(UTIL_SOURCE, "note(", 0);
    let inside = Position::new(
        call.line,
        call.character + u32::try_from("note(".len()).expect("value fits the target integer type"),
    );

    let help = Analyzer::new(&workspace).signature_help(&uri(UTIL), inside);
    let execution_log = executions.take(&workspace);

    let [help] = help.as_slice() else {
        panic!("one signature: {help:?}");
    };

    assert!(help.label.contains("message"), "{}", help.label);
    assert_eq!(
        execution_log.files("analysis"),
        [UTIL, MAIN],
        "signature help inside the call reads its own file and one of its two programs, not both"
    );
}

#[test]
fn should_complete_globals_of_other_files() {
    let workspace = load_project();
    let line_end = find_position(MAIN_SOURCE, "\nnote(", 0);

    let labels = completion_labels(&workspace, MAIN, line_end);

    for name in ["describe", "add", "level", "note", "items"] {
        assert!(labels.iter().any(|label| label == name), "{name} completes");
    }
}

#[test]
fn should_flow_types_through_shared_globals() {
    let workspace = load_project();

    let main = globals_in(&workspace, MAIN, &["items", "names", "picked"]);
    let util = globals_in(&workspace, UTIL, &["items"]);

    assert_eq!(main, ["list<number>", "list<string>", "string"]);
    assert_eq!(util, ["list<unknown>"]);
}

#[test]
fn should_see_globals_of_other_files_when_shadowing() {
    let provider = MemoryProvider::from_iter([
        (
            MAIN,
            "#include \"lib/util.src\"\nf = function\n  helper = 2\n  return helper\nend function\n",
        ),
        (UTIL, "helper = 1\n"),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &[MAIN]);

    let kinds = kinds(&workspace, MAIN);

    assert_eq!(kinds, [DiagnosticKind::CrossFileShadow]);
}

#[test]
fn should_remove_a_library() {
    let mut workspace = load_project();

    let did_remove = workspace.remove_file(&uri(LOG));

    assert!(did_remove);
}

#[test]
fn should_report_what_a_removed_library_provided() {
    let workspace = without_log();

    let util = kinds_and_messages(&workspace, UTIL);
    let main = kinds_and_messages(&workspace, MAIN);

    assert_eq!(
        util,
        [
            (
                DiagnosticKind::MissingImport,
                "Cannot find the imported file \"../shared/log.src\".".to_owned()
            ),
            (
                DiagnosticKind::UnresolvedReference,
                "Cannot find \"note\".".to_owned()
            ),
            (
                DiagnosticKind::UnresolvedReference,
                "Cannot find \"level\".".to_owned()
            ),
        ]
    );
    assert!(main.contains(&(
        DiagnosticKind::UnresolvedReference,
        "Cannot find \"note\".".to_owned()
    )));
}

#[test]
fn should_clear_the_reports_when_a_removed_library_returns() {
    let workspace = with_restored_log();

    let reports: Vec<_> = [MAIN, TOOL, UTIL]
        .into_iter()
        .map(|path| (path, kinds_and_messages(&workspace, path)))
        .collect();

    for (path, messages) in reports {
        assert_eq!(messages, [], "{path}");
    }
}

#[test]
fn should_type_what_a_returned_library_provides() {
    let workspace = with_restored_log();

    let main = globals_in(&workspace, MAIN, &["level"]);

    assert_eq!(main, ["number"]);
}

#[test]
fn should_report_an_include_of_a_missing_file() {
    let (without_extension, _) = with_missing_include("later");
    let (with_extension, _) = with_missing_include("later.src");

    let without_extension = kinds(&without_extension, MAIN);
    let with_extension = kinds(&with_extension, MAIN);

    for kinds in [without_extension, with_extension] {
        assert_eq!(
            kinds,
            [
                DiagnosticKind::MissingImport,
                DiagnosticKind::UnresolvedReference
            ]
        );
    }
}

#[test]
fn should_clear_the_reports_when_a_missing_file_is_opened() {
    let workspace = with_opened_include("later");

    let messages = kinds_and_messages(&workspace, MAIN);

    assert_eq!(messages, []);
}

#[test]
fn should_type_from_a_missing_file_opened_later() {
    let workspace = with_opened_include("later");

    let main = globals_in(&workspace, MAIN, &["x"]);

    assert_eq!(main, ["number"]);
}

#[test]
fn should_clear_the_reports_of_a_file_with_extension_opened_later() {
    let workspace = with_opened_include("later.src");

    let messages = kinds_and_messages(&workspace, MAIN);

    assert_eq!(messages, []);
}

#[test]
fn should_type_from_a_file_with_extension_opened_later() {
    let workspace = with_opened_include("later.src");

    let main = globals_in(&workspace, MAIN, &["x"]);

    assert_eq!(main, ["number"]);
}

#[test]
fn should_clear_the_reports_of_a_missing_file_created_on_disk() {
    let workspace = with_created_include();

    let messages = kinds_and_messages(&workspace, MAIN);

    assert_eq!(messages, []);
}

#[test]
fn should_read_a_missing_file_created_on_disk_on_reload() {
    let workspace = with_created_include();

    let main = globals_in(&workspace, MAIN, &["x"]);

    assert_eq!(main, ["string"]);
}

#[test]
fn should_type_from_an_include_added_to_an_open_file() {
    let workspace = with_extra_include();

    let main = globals_in(&workspace, MAIN, &["got"]);

    assert_eq!(main, ["string"]);
}

#[test]
fn should_resolve_names_of_an_include_added_to_an_open_file() {
    let workspace = with_extra_include();

    let messages = kinds_and_messages(&workspace, MAIN);

    assert_eq!(messages, []);
}

#[test]
fn should_report_names_of_an_include_removed_from_an_open_file() {
    let workspace = without_extra_include();

    let messages = kinds_and_messages(&workspace, MAIN);

    assert_eq!(
        messages,
        [(
            DiagnosticKind::UnresolvedReference,
            "Cannot find \"bonus\".".to_owned()
        )]
    );
}

#[test]
fn should_bind_the_exports_of_an_import_across_folders() {
    let workspace = with_cross_folder_exports();

    let main = globals_in(&workspace, MAIN, &["x"]);

    assert_eq!(main, ["number"]);
}

#[test]
fn should_resolve_an_import_across_folders() {
    let workspace = with_cross_folder_exports();

    let messages = kinds_and_messages(&workspace, MAIN);

    assert_eq!(messages, []);
}

#[test]
fn should_analyze_every_file_on_the_first_query() {
    let (mut workspace, executions) = Executions::create_workspace();

    load_entries(&mut workspace, &build_project());

    let has_analyses = analyze_all(&workspace);
    let execution_log = executions.take(&workspace);

    assert!(has_analyses);
    assert_eq!(
        execution_log.files("analysis"),
        sort_files(vec![MAIN, TOOL, UTIL, MATH, LOG])
    );
}

#[test]
fn should_find_references_without_analyzing_a_file_its_importers_cover() {
    let (mut workspace, executions) = Executions::create_workspace();

    load_entries(&mut workspace, &build_project());

    let locations = Analyzer::new(&workspace).references(&uri(LOG), Position::new(3, 1));
    let execution_log = executions.take(&workspace);

    assert_eq!(locations.len(), 3);
    assert_eq!(execution_log.files("analysis"), sort_files(vec![MAIN, LOG]));
}

#[test]
fn should_search_a_name_only_in_programs_with_a_file_of_their_own_that_contains_it() {
    let (mut workspace, executions) = Executions::create_workspace();
    let provider = MemoryProvider::from_iter([
        (MAIN, "#include \"lib/util.src\"\nprint level\n"),
        (
            TOOL,
            "#include \"lib/util.src\"\n// The level stays.\nprint levels + \"a // level\" // level\n",
        ),
        (MATH, "#include \"util.src\"\nprint level + 1\n"),
        (UTIL, "#include \"../shared/log.src\"\nprint level\n"),
        (LOG, "level = 1\n"),
    ]);

    for entry in [MAIN, TOOL, MATH] {
        workspace.load(&uri(entry), &provider).expect("loads");
    }

    let analyzer = Analyzer::new(&workspace);
    let references = analyzer.references(&uri(LOG), Position::new(1, 1));
    let edit = analyzer
        .rename(&uri(LOG), Position::new(1, 1), "depth")
        .expect("renameable");
    let execution_log = executions.take(&workspace);
    let files: Vec<Uri> = references
        .into_iter()
        .map(|location| location.uri)
        .collect();

    assert_eq!(files, [uri(MATH), uri(UTIL), uri(MAIN), uri(LOG)]);
    assert_eq!(edit.changes.into_keys().collect::<Vec<_>>(), files);
    assert_eq!(
        execution_log.files("analysis"),
        sort_files(vec![MAIN, MATH, LOG])
    );
}

#[test]
fn should_search_programs_that_contain_a_name_in_a_tag_or_as_a_string() {
    for other in [
        "// @param {Level} level\nname = function(level)\n  return level.name\nend function\n",
        "print globals[\"Level\"].name // Level\n",
        "print \"//\" + Level.name\n",
    ] {
        let (mut workspace, executions) = Executions::create_workspace();
        let provider = MemoryProvider::from_iter([
            (MAIN, "print 1\n".to_owned()),
            (TOOL, format!("#include \"shared/log.src\"\n{other}")),
            (LOG, "Level = {\"name\": 1}\n".to_owned()),
        ]);

        load_entries(&mut workspace, &provider);
        let _ = Analyzer::new(&workspace).references(&uri(LOG), Position::new(1, 1));

        assert_eq!(
            executions.take(&workspace).files("analysis"),
            sort_files(vec![TOOL, LOG]),
            "{other}"
        );
    }
}

#[test]
fn should_find_a_member_of_a_variable_that_only_an_importer_defines() {
    let mut workspace = new_workspace(Dialect::GreyScript);
    let provider = MemoryProvider::from_iter([
        (MAIN, "app = {\"log\": {}}\n#include \"shared/log.src\"\n"),
        (LOG, "app.log._read = 1\nprint app.log._read\n"),
    ]);

    load_entries(&mut workspace, &provider);

    let references = Analyzer::new(&workspace).references(&uri(LOG), Position::new(1, 10));

    assert_eq!(references.len(), 2, "{references:?}");
}

#[test]
fn should_analyze_programs_at_the_same_time_once() {
    let (mut workspace, executions) = Executions::create_workspace();
    let provider = MemoryProvider::from_iter([
        (MAIN, "#include \"shared/log.src\"\nprint level\n"),
        (TOOL, "#include \"shared/log.src\"\nprint level + 1\n"),
        (LOG, "level = 1\n"),
    ]);

    load_entries(&mut workspace, &provider);

    let analyzer = Analyzer::new(&workspace);

    analyzer.analyze_programs(&[uri(MAIN), uri(TOOL), uri(LOG)], || false);

    assert_eq!(
        executions.take(&workspace).files("analysis"),
        sort_files(vec![MAIN, TOOL, LOG])
    );
    assert_eq!(analyzer.references(&uri(LOG), Position::new(1, 1)).len(), 3);
    assert!(executions.take(&workspace).files("analysis").is_empty());
}

#[test]
fn should_stop_analyzing_programs_once_cancelled() {
    let (mut workspace, executions) = Executions::create_workspace();
    let provider = MemoryProvider::from_iter([(MAIN, "print 1\n"), (TOOL, "print 2\n")]);

    load_entries(&mut workspace, &provider);
    Analyzer::new(&workspace).analyze_programs(&[uri(MAIN), uri(TOOL)], || true);

    assert!(executions.take(&workspace).files("analysis").is_empty());
}

#[test]
fn should_keep_no_diagnostics_of_an_interrupted_analysis() {
    let mut workspace = new_workspace(Dialect::GreyScript);
    let provider = MemoryProvider::from_iter([(MAIN, "print 1\nprint missing\nprint 3\n")]);

    load_entries(&mut workspace, &provider);

    let analyzer = Analyzer::new(&workspace);
    let roots = [(uri(MAIN), RootKind::Program)];
    let mut cache = DiagnosticCache::default();
    let checks = AtomicUsize::new(0);

    let is_complete = cache.update(analyzer, &roots, 2, false, || {
        checks.fetch_add(1, Ordering::SeqCst) > 2
    });

    assert!(!is_complete);
    assert!(!cache.is_current(analyzer, &uri(MAIN), &uri(MAIN), RootKind::Program));
    assert!(cache.update(analyzer, &roots, 2, false, || false));
    assert!(cache.is_current(analyzer, &uri(MAIN), &uri(MAIN), RootKind::Program));
}

#[test]
fn should_sort_programs_by_their_number_of_files() {
    let mut workspace = new_workspace(Dialect::GreyScript);
    let provider = MemoryProvider::from_iter([
        (
            MAIN,
            "#include \"lib/util.src\"\n#include \"shared/log.src\"\n",
        ),
        (UTIL, "#include \"math.src\"\n"),
        (MATH, "one = 1\n"),
        (TOOL, "#include \"shared/log.src\"\n"),
        (LOG, "level = 1\n"),
    ]);

    load_entries(&mut workspace, &provider);

    let mut roots = [MAIN, TOOL, LOG].map(|path| (uri(path), RootKind::Program));

    Analyzer::new(&workspace).sort_by_size(&mut roots);

    assert_eq!(roots.map(|(root, _)| root), [LOG, TOOL, MAIN].map(uri));
}

#[test]
fn should_find_the_files_loaded_with_all_their_imports() {
    let mut workspace = new_workspace(Dialect::GreyScript);
    let provider = MemoryProvider::from_iter([
        (MAIN, "#include \"lib/util.src\"\n"),
        (UTIL, "#include \"math.src\"\n"),
        (TOOL, "#include \"shared/log.src\"\n"),
        (LOG, "level = 1\n"),
    ]);

    for entry in [MAIN, TOOL] {
        let _ = workspace.load(&uri(entry), &provider);
    }

    let analyzer = Analyzer::new(&workspace);
    let loaded_files: Vec<&str> = [MAIN, UTIL, TOOL, LOG]
        .into_iter()
        .filter(|path| {
            let file = workspace.file(&uri(path)).expect("a loaded file");

            analyzer.find_loaded_files().contains(&file)
        })
        .collect();

    assert_eq!(loaded_files, [TOOL, LOG]);
}

#[test]
fn should_search_a_member_by_its_own_name_instead_of_the_name_of_its_map() {
    let (mut workspace, executions) = Executions::create_workspace();
    let provider = MemoryProvider::from_iter([
        (MAIN, "#include \"shared/log.src\"\nprint Box.value\n"),
        (TOOL, "#include \"shared/log.src\"\nprint Box.size\n"),
        (LOG, "Box = {\"size\": 1}\nBox.value = 1\n"),
    ]);

    load_entries(&mut workspace, &provider);

    let locations = Analyzer::new(&workspace).references(&uri(LOG), Position::new(2, 5));
    let execution_log = executions.take(&workspace);

    assert_eq!(locations.len(), 2);
    assert_eq!(execution_log.files("analysis"), sort_files(vec![MAIN, LOG]));
}

#[test]
fn should_follow_an_import_alias_into_programs_that_only_contain_the_alias() {
    let provider = MemoryProvider::from_iter([
        (MAIN, "#import {depth} from \"lib/util.src\"\nprint depth\n"),
        (
            UTIL,
            "#import {level as depth} from \"../shared/log.src\"\nexport depth = depth\n",
        ),
        (LOG, "export level = 1\n"),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &[MAIN]);

    let locations = Analyzer::new(&workspace).references(&uri(LOG), Position::new(1, 9));
    let has_alias_use = locations
        .iter()
        .any(|location| location.uri == uri(MAIN) && location.range.start.line == 2);

    assert!(has_alias_use, "{locations:?}");
}

#[test]
fn should_find_references_without_analyzing_a_file_that_reads_the_member_on_an_unknown_type() {
    let (mut workspace, executions) = Executions::create_workspace();
    let provider = MemoryProvider::from_iter([
        (MAIN, "#include \"tool.src\"\n"),
        (
            TOOL,
            "#include \"shared/log.src\"\nread = function(item)\n  return item.value\nend function\n",
        ),
        (LOG, "Box = {}\nBox.value = 1\n"),
    ]);

    load_entries(&mut workspace, &provider);

    let analyzer = Analyzer::new(&workspace);
    let locations = analyzer.references(&uri(LOG), Position::new(2, 5));
    let possible_locations = analyzer.possible_references(&uri(LOG), Position::new(2, 5));
    let execution_log = executions.take(&workspace);
    let files = |locations: Vec<Location>| -> Vec<Uri> {
        locations.into_iter().map(|location| location.uri).collect()
    };

    assert_eq!(files(locations), [uri(LOG)]);
    assert_eq!(files(possible_locations), [uri(TOOL)]);
    assert_eq!(execution_log.files("analysis"), sort_files(vec![MAIN, LOG]));
}

#[test]
fn should_find_references_in_a_file_another_program_only_reads_types_of() {
    let provider = MemoryProvider::from_iter([
        (MAIN, "#include type \"tool.src\"\n"),
        (TOOL, "#include \"shared/log.src\"\nnote(\"tool\")\n"),
        (LOG, LOG_SOURCE),
    ]);
    let workspace = load(Dialect::Greybel, &provider, &[MAIN]);

    let locations = Analyzer::new(&workspace).references(&uri(LOG), Position::new(3, 1));
    let files: Vec<_> = locations.into_iter().map(|location| location.uri).collect();

    assert_eq!(files, [uri(LOG), uri(TOOL)]);
}

#[test]
fn should_rerun_nothing_without_an_edit() {
    let (workspace, executions) = with_single_analysis();

    let has_analyses = analyze_all(&workspace);
    let execution_log = executions.take(&workspace);

    assert!(has_analyses);
    assert_eq!(execution_log.files("analysis"), [] as [&str; 0]);
}

#[test]
fn should_rerun_only_an_edited_entry() {
    let (mut workspace, executions) = with_edits(0);
    let [(path, source), ..] = workspace_edits();

    workspace.set_file(&uri(path), source.as_str());

    let has_analyses = analyze_all(&workspace);
    let execution_log = executions.take(&workspace);

    assert!(has_analyses);
    assert_eq!(execution_log.files("parse"), [TOOL]);
    assert_eq!(execution_log.files("analysis"), [TOOL]);
}

#[test]
fn should_rerun_the_entries_including_an_edited_library() {
    let (mut workspace, executions) = with_edits(1);
    let [_, (path, source), _] = workspace_edits();

    workspace.set_file(&uri(path), source.as_str());

    let has_analyses = analyze_all(&workspace);
    let execution_log = executions.take(&workspace);

    assert!(has_analyses);
    assert_eq!(
        execution_log.files("analysis"),
        sort_files(vec![MAIN, MATH])
    );
}

#[test]
fn should_rerun_every_file_reaching_an_edited_shared_library() {
    let (mut workspace, executions) = with_edits(2);
    let [.., (path, source)] = workspace_edits();

    workspace.set_file(&uri(path), source.as_str());

    let has_analyses = analyze_all(&workspace);
    let execution_log = executions.take(&workspace);

    assert!(has_analyses);
    assert_eq!(
        execution_log.files("analysis"),
        sort_files(vec![MAIN, TOOL, UTIL, MATH, LOG])
    );
}

#[test]
fn should_match_workspace_symbols_by_subsequence() {
    let workspace = load_project();

    let subsequence = workspace_symbols(&workspace, "DSC");
    let unmatched_symbols = workspace_symbols(&workspace, "message");

    assert_eq!(
        subsequence,
        [("describe".to_owned(), UTIL.to_owned(), None)]
    );
    assert_eq!(
        unmatched_symbols,
        Vec::<(String, String, Option<String>)>::new()
    );
}

#[test]
fn should_list_every_workspace_symbol_for_an_empty_query() {
    let workspace = load_project();

    let names: Vec<String> = workspace_symbols(&workspace, "")
        .into_iter()
        .map(|(name, _, _)| name)
        .collect();

    for name in [
        "add", "append", "current", "describe", "level", "note", "total",
    ] {
        assert!(names.iter().any(|known| known == name), "{name} is listed");
    }
}

#[test]
fn should_name_the_function_of_a_nested_workspace_symbol() {
    let mut workspace = new_workspace(Dialect::Greybel);

    workspace.set_file(&uri(MAIN), "outer = function\n  inner = 1\nend function");

    let nested_symbols: Vec<(String, Option<String>)> = Analyzer::new(&workspace)
        .workspace_symbols("inner")
        .into_iter()
        .map(|symbol| (symbol.name, symbol.container))
        .collect();

    assert_eq!(
        nested_symbols,
        [("inner".to_owned(), Some("outer".to_owned()))]
    );
}

#[test]
fn should_complete_type_include_paths_like_include_paths() {
    let mut workspace = load_project();

    workspace.set_file(&uri(TOOL), TYPE_INCLUDE_PREFIX);

    let labels: Vec<String> = file_completions(&workspace, TYPE_INCLUDE_PREFIX)
        .into_iter()
        .map(|(label, ..)| label)
        .collect();

    assert_eq!(labels, ["lib/math.src", "lib/util.src"]);
}

#[test]
fn should_complete_include_paths_relative_to_the_document() {
    let mut workspace = load_project();

    workspace.set_file(&uri(TOOL), INCLUDE_PREFIX);

    let completions = file_completions(&workspace, INCLUDE_PREFIX);

    for (label, _, new_text) in &completions {
        assert_eq!(new_text, label);
    }

    let paths: Vec<(String, String)> = completions
        .into_iter()
        .map(|(label, detail, _)| (label, detail))
        .collect();

    assert_eq!(
        paths,
        [
            ("lib/math.src".to_owned(), MATH.to_owned()),
            ("lib/util.src".to_owned(), UTIL.to_owned()),
        ]
    );
}

#[test]
fn should_complete_absolute_import_paths() {
    let mut workspace = load_project();
    let mut options = Analyzer::document_options(Dialect::Greybel);

    options.resolution = PathResolution::default().with_folders([uri("/project")]);
    workspace.set_options(options);
    type_in_tool(&mut workspace, &[INCLUDE_PREFIX]);

    let source = "#import Log from \"/sh";

    workspace.set_file(&uri(TOOL), source);

    let completions = file_completions(&workspace, source);

    for (label, _, new_text) in &completions {
        assert_eq!(new_text, label);
    }

    let paths: Vec<(String, String)> = completions
        .into_iter()
        .map(|(label, detail, _)| (label, detail))
        .collect();

    assert_eq!(paths, [("/shared/log.src".to_owned(), LOG.to_owned())]);
}

#[test]
fn should_complete_absolute_imports_from_a_nested_document() {
    let mut workspace = load_project();
    let mut options = Analyzer::document_options(Dialect::Greybel);

    options.resolution = PathResolution::default().with_folders([uri("/project")]);
    workspace.set_options(options);

    let document = uri("/project/src/editor/tool.src");
    let source = "#include \"/sh";

    workspace.set_file(&document, source);

    let labels: Vec<String> = Analyzer::new(&workspace)
        .completions(&document, Position::new(1, 14))
        .into_iter()
        .filter(|item| item.kind == CompletionItemKind::File)
        .map(|item| item.label)
        .collect();

    assert_eq!(labels, ["/shared/log.src"]);
}

#[test]
fn should_complete_no_paths_in_plain_strings() {
    let mut workspace = load_project();

    type_in_tool(&mut workspace, &[INCLUDE_PREFIX, IMPORT_PREFIX]);

    let source = "#include \"lib/util.src\"\nprint \"lib/";

    workspace.set_file(&uri(TOOL), source);

    let completions = file_completions(&workspace, source);

    assert!(completions.is_empty(), "plain strings complete no paths");
}

#[test]
fn should_complete_import_code_paths_relative_to_the_project() {
    let workspace = with_import_above_project();

    let paths = completion_labels(&workspace, TOOL, Position::new(2, 31));

    assert_eq!(paths, Vec::<String>::new(), "relative to /project, not /");
}

#[test]
fn should_replace_the_typed_prefix_of_an_import_code_path() {
    let mut workspace = with_import_above_project();
    let _ = Analyzer::new(&workspace).completions(&uri(TOOL), Position::new(2, 31));

    workspace.set_file(&uri(TOOL), "x = 1\nimport_code(\"lib/m");

    let item = Analyzer::new(&workspace)
        .completions(&uri(TOOL), Position::new(2, 19))
        .into_iter()
        .next();

    let item = item.expect("a path");

    assert_eq!(item.label, "lib/math.src");

    let edit = item.text_edit.expect("an edit");

    assert_eq!(
        (edit.range.start, edit.range.end),
        (Position::new(2, 14), Position::new(2, 19))
    );
}

#[test]
fn should_offer_to_include_the_file_defining_an_unresolved_name() {
    let (dialect, line) = (Dialect::Greybel, 3);

    let actions = include_actions(dialect, line);

    for (kind, ..) in &actions {
        assert_eq!(*kind, DiagnosticKind::UnresolvedReference);
    }

    let actions: Vec<_> = actions
        .into_iter()
        .map(|(_, title, preferred, text, start)| (title, preferred, text, start))
        .collect();

    assert_eq!(
        actions,
        [(
            "Add #include \"shared/log.src\";".to_owned(),
            true,
            "#include \"shared/log.src\";\n".to_owned(),
            Position::new(2, 1)
        )]
    );
}

#[test]
fn should_offer_include_and_import_code_in_greyscript() {
    let (dialect, line) = (Dialect::GreyScript, 3);

    let actions = include_actions(dialect, line);

    for (kind, ..) in &actions {
        assert_eq!(*kind, DiagnosticKind::UnresolvedReference);
    }

    assert_eq!(
        actions
            .into_iter()
            .map(|(_, title, preferred, _, _)| (title, preferred))
            .collect::<Vec<_>>(),
        [
            ("Add #include \"shared/log.src\";".to_owned(), true),
            ("Add import_code(\"shared/log.src\")".to_owned(), false),
        ]
    );
}

#[test]
fn should_offer_no_include_where_none_applies() {
    let undefined_case = (Dialect::Greybel, 4);
    let resolved_case = (Dialect::Greybel, 2);
    let miniscript = (Dialect::MiniScript, 3);

    let undefined_case = include_actions(undefined_case.0, undefined_case.1);
    let resolved_case = include_actions(resolved_case.0, resolved_case.1);
    let miniscript = include_actions(miniscript.0, miniscript.1);

    assert!(undefined_case.is_empty(), "nothing defines it");
    assert!(resolved_case.is_empty(), "add is resolved");
    assert!(miniscript.is_empty(), "MiniScript has no includes");
}

#[test]
fn should_run_a_file_included_by_a_root_from_the_root() {
    let workspace = with_root_include();

    let included_entries = labels(&Analyzer::new(&workspace).entry_uris(&uri("/app/b.src")));
    let root = labels(&Analyzer::new(&workspace).entry_uris(&uri("/app/main.src")));

    assert_eq!(included_entries, ["/app/main.src"]);
    assert_eq!(root, ["/app/main.src"]);
}

#[test]
fn should_check_a_file_included_by_a_root_where_it_runs() {
    let workspace = with_root_include();

    let included_messages = message_texts(&workspace, "/app/b.src");
    let root = Analyzer::new(&workspace).diagnostics(&uri("/app/main.src"));

    assert_eq!(included_messages, ["Cannot find \"missing\"."]);
    assert!(root.is_empty());
}

#[test]
fn should_hover_names_of_a_file_included_by_a_root() {
    let workspace = with_root_include();

    let result = Analyzer::new(&workspace).hover(&uri("/app/b.src"), Position::new(2, 7));
    let helper = Analyzer::new(&workspace).hover(&uri("/app/b.src"), Position::new(1, 11));

    assert_eq!(result.expect("a hover").text, "result: number");
    assert_eq!(
        helper
            .expect("a hover")
            .documentation
            .and_then(|documentation| documentation.description),
        Some("Doubles.".to_owned())
    );
}

#[test]
fn should_define_a_name_of_a_sibling_include() {
    let workspace = with_root_include();

    let definitions: Vec<String> = Analyzer::new(&workspace)
        .definition(&uri("/app/b.src"), Position::new(1, 11))
        .into_iter()
        .map(|location| location.uri.label())
        .collect();

    assert_eq!(definitions, ["/app/a.src"]);
}

#[test]
fn should_complete_a_name_of_a_sibling_include() {
    let workspace = with_root_include();

    let completions =
        Analyzer::new(&workspace).completions(&uri("/app/b.src"), Position::new(3, 7));

    assert!(completions.iter().any(|item| item.label == "helper"));
}

#[test]
fn should_run_a_file_from_every_entry_reaching_it() {
    let workspace = with_multiple_entries();

    let entries = labels(&Analyzer::new(&workspace).entry_uris(&uri("/app/b.src")));

    assert_eq!(entries, ["/app/main.src", "/app/other.src"]);
}

#[test]
fn should_report_what_any_entry_running_a_file_finds() {
    let workspace = with_multiple_entries();

    let messages = message_texts(&workspace, "/app/b.src");

    assert_eq!(
        messages,
        [
            "Cannot find \"helper\". (when run from /app/other.src)",
            "Unused parameter \"unused\"; name it \"_unused\" if callers need the parameter.",
        ],
        "an error of one entry names it; one found by every entry appears once, as is"
    );
}

#[test]
fn should_read_later_definitions_in_time_in_a_file_included_in_a_loop() {
    let workspace = with_loop_include();

    let step = Analyzer::new(&workspace).diagnostics(&uri("/app/step.src"));

    assert!(step.is_empty(), "{step:?}");
}

#[test]
fn should_report_a_read_before_definition_in_a_file_included_once() {
    let workspace = with_loop_include();

    let plain = kinds(&workspace, "/app/plain.src");

    assert_eq!(plain, [DiagnosticKind::UseBeforeDefinition]);
}

#[test]
fn should_run_the_files_of_barrels_from_the_entry() {
    let workspace = with_barrels();

    let entries = labels(&Analyzer::new(&workspace).entry_uris(&uri("/app/views/page.src")));

    assert_eq!(entries, ["/app/main.src"]);
}

#[test]
fn should_type_globals_of_files_another_barrel_includes() {
    let workspace = with_barrels();
    let hover = |line: u32, column: u32| {
        Analyzer::new(&workspace)
            .hover(&uri("/app/views/page.src"), Position::new(line, column))
            .expect("a hover")
            .text
    };

    let text = hover(2, 2);
    let total = hover(3, 2);

    assert_eq!(text, "text: string");
    assert_eq!(total, "total: number");
}

#[test]
fn should_resolve_names_of_files_another_barrel_includes() {
    let workspace = with_barrels();

    let page = message_texts(&workspace, "/app/views/page.src");
    let stray = message_texts(&workspace, "/app/stray.src");

    assert_eq!(page, ["Cannot find \"unknownThing\"."]);
    assert_eq!(stray, ["Cannot find \"User\"."]);
}

#[test]
fn should_search_a_local_variable_only_in_its_file() {
    let other =
        "#include \"shared/log.src\"\nread = function(level)\n  return level\nend function\n";

    for (body, files) in [
        ("return level", vec![LOG]),
        ("return locals", vec![MAIN, TOOL, LOG]),
    ] {
        let (mut workspace, executions) = Executions::create_workspace();
        let provider = MemoryProvider::from_iter([
            (MAIN, other.to_owned()),
            (TOOL, other.to_owned()),
            (
                LOG,
                format!("write = function(level)\n  print level\n  {body}\nend function\n"),
            ),
        ]);

        load_entries(&mut workspace, &provider);

        let position = Position::new(1, 18);
        let analyzer = Analyzer::new(&workspace);
        let references = analyzer.references(&uri(LOG), position);
        let edit = analyzer
            .rename(&uri(LOG), position, "depth")
            .expect("renameable");

        assert!(references.len() >= 2, "{references:?}");
        assert!(references.iter().all(|location| location.uri == uri(LOG)));
        assert_eq!(edit.changes.into_keys().collect::<Vec<_>>(), [uri(LOG)]);
        assert_eq!(
            analyzer.search_program_uris(&uri(LOG), position).len(),
            files.len(),
            "{body}"
        );
        assert_eq!(
            executions.take(&workspace).files("analysis"),
            sort_files(files),
            "{body}"
        );
    }
}

#[test]
fn should_find_implementations_only_in_the_programs_naming_a_descendant_found_so_far() {
    let (mut workspace, executions) = Executions::create_workspace();
    let provider = MemoryProvider::from_iter([
        (
            MAIN,
            "#include \"lib/util.src\"\nclass Puppy extends Dog\nend class\n",
        ),
        (
            UTIL,
            "#include \"../shared/log.src\"\nclass Dog extends Animal\nend class\n",
        ),
        (LOG, "class Animal\nend class\n"),
        (TOOL, "x = 1\n"),
    ]);

    for entry in [MAIN, TOOL] {
        workspace.load(&uri(entry), &provider).expect("loads");
    }

    executions.take(&workspace);

    let locations = Analyzer::new(&workspace).implementations(&uri(LOG), Position::new(1, 7));
    let files: Vec<Uri> = locations.into_iter().map(|location| location.uri).collect();

    assert_eq!(files, [uri(UTIL), uri(MAIN)]);
    assert_eq!(
        executions.take(&workspace).files("analysis"),
        sort_files(vec![MAIN, UTIL, LOG])
    );
}

#[test]
fn should_prepare_a_type_hierarchy_by_analyzing_only_the_files_own_program() {
    let (mut workspace, executions) = Executions::create_workspace();
    let provider = MemoryProvider::from_iter([
        (MAIN, "#include \"lib/util.src\"\nclass Animal\nend class\n"),
        (
            TOOL,
            "#include \"lib/util.src\"\nclass Dog extends Animal\nend class\n",
        ),
        (UTIL, UTIL_SOURCE),
        (LOG, LOG_SOURCE),
    ]);

    for entry in [MAIN, TOOL] {
        workspace.load(&uri(entry), &provider).expect("loads");
    }

    executions.take(&workspace);

    let items = Analyzer::new(&workspace).prepare_type_hierarchy(&uri(MAIN), Position::new(2, 7));

    assert_eq!(items.len(), 1);
    assert_eq!(
        executions.take(&workspace).files("analysis"),
        sort_files(vec![MAIN])
    );
}
