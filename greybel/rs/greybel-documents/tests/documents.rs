use greybel_core::Dialect;
use greybel_documents::{
    Cycle, DependencyResolver, DocumentOptions, ImportKind, ModuleGraph, NativeImportMode,
    Resolution, ResourceRequest, Workspace,
};
use greybel_test_support::editor::documents::format_graph_outline;
use greybel_test_support::future::block_on;

use crate::support::{
    PROJECT, TYPE_INCLUDE, advance_resolver, create_broken_main_in_unsafe_mode,
    create_content_response, create_miniscript_main, create_options, create_recording_provider,
    create_relative_request, create_reloaded_workspace_with_include,
    create_resolver_with_completed_a_read_after_main_edit,
    create_resolver_with_completed_a_read_after_unrelated_change,
    create_resolver_with_completed_b_read, create_resolver_with_completed_c_read,
    create_resolver_with_pending_a_read_after_main_edit, create_resolver_with_replaced_a,
    create_resolver_with_resolved_a, create_resolver_with_resolved_b,
    create_resolver_with_resolved_c, create_resolver_with_stale_a_read, create_uri,
    create_workspace_with_added_include, create_workspace_with_available_targets,
    create_workspace_with_checked_missing_targets, create_workspace_with_existing_include,
    create_workspace_with_include_a, create_workspace_with_missing_targets,
    create_workspace_with_removed_dependency, create_workspace_with_restored_include,
    create_workspace_with_two_edits, create_workspace_without_include, load_graph,
};

#[test]
fn should_read_every_file_once() {
    let provider = create_recording_provider(PROJECT);

    let graph: ModuleGraph = ModuleGraph::load(
        &create_uri("/main.src"),
        &create_options(Dialect::Greybel),
        &provider,
    )
    .expect("loads");

    let mut reads: Vec<String> = provider
        .take()
        .into_iter()
        .filter(|call| call.starts_with("read"))
        .collect();

    reads.sort();
    assert_eq!(reads, ["read /a.src", "read /b.src", "read /main.src"]);
    assert_eq!(
        format_graph_outline(&graph),
        [
            "/main.src ModuleId(0) [ModuleId(1), ModuleId(2)]",
            "/b.src ModuleId(1) [ModuleId(2)]",
            "/a.src ModuleId(2) []"
        ]
    );

    let main = graph.module(graph.entry().expect("entry"));

    assert_eq!(main.injection(main.ast.injects[0]), Some("print 1"));

    let b = main.dependencies()[0].module;

    assert!(graph.module(b).is_imported());
    assert!(!graph.module(main.dependencies()[1].module).is_imported());
}

#[test]
fn should_load_the_same_graph_asynchronously() {
    let provider = create_recording_provider(PROJECT);
    let expected_outline = format_graph_outline(&load_graph(PROJECT).expect("loads"));

    let async_graph: ModuleGraph = block_on(ModuleGraph::load_async(
        &create_uri("/main.src"),
        &create_options(Dialect::Greybel),
        &provider,
    ))
    .expect("loads");

    assert_eq!(format_graph_outline(&async_graph), expected_outline);
}

#[test]
fn should_record_a_cycle_not_fail_on_it() {
    let files = [
        ("/main.src", "#import a from \"a.src\""),
        ("/a.src", "#import b from \"b.src\""),
        ("/b.src", "#import a from \"a.src\""),
    ];
    let graph = load_graph(&files).expect("loads");

    assert_eq!(
        graph.cycle(),
        Some(&Cycle {
            from: create_uri("/b.src"),
            to: create_uri("/a.src")
        })
    );
    assert_eq!(graph.len(), 3);
    assert_eq!(
        graph.dependency_order(graph.entry().expect("entry")).len(),
        3
    );
}

#[test]
fn should_repeat_only_the_files_that_an_include_inserts() {
    let shared =
        "#import once from \"once.src\"\n#include_once \"util.src\"\n#include \"part.src\"";
    let files = [
        (
            "/main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"",
        ),
        ("/a.src", shared),
        ("/b.src", shared),
        ("/once.src", "print \"once\""),
        ("/util.src", "print \"util\""),
        ("/part.src", "print \"part\""),
    ];
    let graph = load_graph(&files).expect("loads");

    let sources: Vec<&str> = graph
        .dependency_order(graph.entry().expect("entry"))
        .into_iter()
        .map(|ast| ast.source())
        .collect();

    assert_eq!(
        sources,
        [
            files[0].1,
            shared,
            "print \"once\"",
            "print \"util\"",
            "print \"part\"",
            shared,
            "print \"part\"",
        ]
    );
}

#[test]
fn should_name_who_asked_for_a_missing_file() {
    let projects: [&[(&str, &str)]; 3] = [
        &[("/main.src", "#include \"missing\"")],
        &[("/main.src", "print #inject \"missing\"")],
        &[],
    ];
    let [include, injection, target] = projects.map(|files| load_graph(files).err());

    assert_eq!(
        include.as_deref(),
        Some("Dependency /missing.src does not exist.")
    );
    assert_eq!(
        injection.as_deref(),
        Some("Injection /missing.src does not exist.")
    );
    assert_eq!(target.as_deref(), Some("Target /main.src does not exist."));
}

#[test]
fn should_report_errors_level_by_level() {
    let projects: [&[(&str, &str)]; 2] = [
        &[
            ("/main.src", "#include \"a.src\"\n#include \"missing\""),
            ("/a.src", "print ("),
        ],
        &[
            ("/main.src", "#include \"a.src\"\n#include \"missing\""),
            ("/a.src", "#include \"broken.src\""),
            ("/broken.src", "print ("),
        ],
    ];
    let [syntax, missing] = projects.map(|files| load_graph(files).err().expect("broken"));

    assert_eq!(
        syntax,
        "got EOL where number, string, or identifier is required"
    );
    assert_eq!(missing, "Dependency /missing.src does not exist.");
}

#[test]
fn should_read_nothing_after_an_edit_without_new_includes() {
    let (mut workspace, provider) = create_workspace_with_existing_include();

    workspace
        .load(&create_uri("/main.src"), &provider)
        .expect("loads");
    assert!(provider.take().is_empty(), "nothing new to read");
}

#[test]
fn should_read_only_a_new_include_after_an_edit() {
    let (mut workspace, provider) = create_workspace_with_added_include();

    workspace
        .load(&create_uri("/main.src"), &provider)
        .expect("loads");
    assert_eq!(provider.take(), ["relative /main.src b.src", "read /b.src"]);
}

#[test]
fn should_resolve_a_new_include_after_an_edit() {
    let (workspace, _provider) = create_reloaded_workspace_with_include();
    let main = workspace.file(&create_uri("/main.src")).expect("loaded");
    let db = workspace.db();
    let dependencies: Vec<String> = main
        .resolved_imports(db)
        .iter()
        .map(|(_, file)| file.uri(db).label())
        .collect();

    assert_eq!(dependencies, ["/a.src", "/b.src"]);
}

#[test]
fn should_keep_the_dependents_after_an_edit_adding_an_include() {
    let (workspace, _provider) = create_reloaded_workspace_with_include();
    let dependents = workspace.dependents(&create_uri("/a.src"));

    assert_eq!(dependents, [create_uri("/main.src")]);
}

#[test]
fn should_build_the_graph_with_a_new_include_after_an_edit() {
    let (workspace, _provider) = create_reloaded_workspace_with_include();
    let graph: ModuleGraph = workspace
        .module_graph(&create_uri("/main.src"))
        .expect("loads");

    assert_eq!(graph.len(), 3);
}

#[test]
fn should_report_a_removed_file_as_missing() {
    let workspace = create_workspace_with_removed_dependency();
    let error = workspace
        .module_graph(&create_uri("/main.src"))
        .err()
        .map(|error| error.to_string());

    assert_eq!(error.as_deref(), Some("Dependency /a.src does not exist."));
}

#[test]
fn should_build_the_graph_again_once_a_removed_file_is_set() {
    let mut workspace = create_workspace_with_removed_dependency();
    let _ = workspace.module_graph(&create_uri("/main.src"));

    workspace.set_file(&create_uri("/a.src"), "x = 2");

    let graph = workspace.module_graph(&create_uri("/main.src"));

    assert!(graph.is_ok());
}

#[test]
fn should_fail_the_graph_while_targets_are_missing() {
    let (workspace, _provider) = create_workspace_with_missing_targets();
    let graph = workspace.module_graph(&create_uri("/main.src"));

    assert!(graph.is_err());
}

#[test]
fn should_look_up_a_missing_target_on_every_load() {
    let (mut workspace, provider) = create_workspace_with_checked_missing_targets();

    workspace
        .load(&create_uri("/main.src"), &provider)
        .expect("loads");
    assert_eq!(
        provider.take(),
        [
            "relative /main.src a",
            "relative /main.src b.src",
            "read /a.src",
            "read /b.src"
        ]
    );
}

#[test]
fn should_build_the_graph_once_missing_targets_exist() {
    let (workspace, _provider) = create_workspace_with_available_targets();
    let graph = workspace.module_graph(&create_uri("/main.src"));

    assert!(graph.is_ok());
}

#[test]
fn should_read_nothing_once_every_target_is_read() {
    let (mut workspace, provider) = create_workspace_with_available_targets();
    let _ = workspace.module_graph(&create_uri("/main.src"));

    workspace
        .load(&create_uri("/main.src"), &provider)
        .expect("loads");
    assert!(provider.take().is_empty(), "everything is read");
}

#[test]
fn should_parse_a_tree_with_its_errors_in_unsafe_mode() {
    let (workspace, file) = create_broken_main_in_unsafe_mode();

    let parse_result = file.parse(workspace.db());

    assert!(parse_result.ast().is_some());
    assert!(!parse_result.errors().is_empty());
}

#[test]
fn should_find_the_imports_of_a_broken_file_in_unsafe_mode() {
    let (workspace, file) = create_broken_main_in_unsafe_mode();
    let _ = file.parse(workspace.db());

    let imports = file.imports(workspace.db());

    assert_eq!(imports.dependencies().count(), 1);
}

#[test]
fn should_parse_miniscript_without_errors() {
    let (workspace, file) = create_miniscript_main();

    let parse_result = file.parse(workspace.db());

    assert!(parse_result.errors().is_empty());
}

#[test]
fn should_find_no_imports_in_miniscript() {
    let (workspace, file) = create_miniscript_main();
    let _ = file.parse(workspace.db());

    let imports = file.imports(workspace.db());

    assert!(imports.is_empty());
}

#[test]
fn should_follow_the_options_for_native_imports() {
    let files = [
        (
            "/main.src",
            "import_code(\"a.src\")\nimport_code(\"b.src\") // no-emit",
        ),
        ("/a.src", "x = 1"),
        ("/b.src", "y = 2"),
    ];
    let native = ImportKind::NativeImport;
    let [evaluation_imports, emission_imports] =
        [NativeImportMode::Evaluation, NativeImportMode::Emission].map(|native_imports| {
            let options = DocumentOptions {
                native_imports,
                ..create_options(Dialect::GreyScript)
            };
            let graph: ModuleGraph = ModuleGraph::load(
                &create_uri("/main.src"),
                &options,
                &create_recording_provider(&files),
            )
            .expect("loads");

            graph
                .module(graph.entry().expect("entry"))
                .dependencies()
                .iter()
                .map(|edge| (edge.kind, graph.module(edge.module).uri.label()))
                .collect::<Vec<_>>()
        });

    assert_eq!(
        evaluation_imports,
        [(native, "/a.src".to_owned()), (native, "/b.src".to_owned())]
    );
    assert_eq!(emission_imports, [(native, "/a.src".to_owned())]);
}

#[test]
fn should_ask_where_an_include_is_first() {
    let mut workspace = Workspace::new(create_options(Dialect::Greybel));

    workspace.set_file(&create_uri("/main.src"), "#include \"a.src\"");

    let mut resolver = DependencyResolver::new(create_uri("/main.src"));
    let requests = advance_resolver(&mut resolver, &workspace);

    assert_eq!(requests, [create_relative_request("/main.src", "a.src")]);
}

#[test]
fn should_ask_to_read_an_include_once_it_is_found() {
    let (workspace, mut resolver) = create_resolver_with_resolved_a();
    let requests = advance_resolver(&mut resolver, &workspace);

    assert_eq!(requests, [ResourceRequest::Read(create_uri("/a.src"))]);
}

#[test]
fn should_resolve_while_the_workspace_changes_in_between() {
    let (workspace, mut resolver) = create_resolver_with_completed_a_read_after_unrelated_change();
    let resolution = resolver.advance(&workspace);

    assert_eq!(resolution, Resolution::Complete);
}

#[test]
fn should_record_dependents_when_resolving_step_by_step() {
    let (workspace, mut resolver) = create_resolver_with_completed_a_read_after_unrelated_change();

    resolver.advance(&workspace);

    let dependents = workspace.dependents(&create_uri("/a.src"));

    assert_eq!(dependents, [create_uri("/main.src")]);
}

#[test]
fn should_keep_the_set_text_over_a_read_answered_later() {
    let (mut workspace, mut resolver) = create_resolver_with_replaced_a();

    resolver.process_responses(&mut workspace, vec![create_content_response("x = 1")]);

    let a = workspace.file(&create_uri("/a.src")).expect("set");

    assert_eq!(
        a.text(workspace.db()).as_deref(),
        Some("#include \"b.src\""),
        "the editor's text wins over the outdated read"
    );
}

#[test]
fn should_follow_the_includes_of_the_set_text() {
    let (workspace, mut resolver) = create_resolver_with_stale_a_read();
    let requests = advance_resolver(&mut resolver, &workspace);

    assert_eq!(requests, [create_relative_request("/a.src", "b.src")]);
}

#[test]
fn should_ask_to_read_an_include_of_the_set_text() {
    let (workspace, mut resolver) = create_resolver_with_resolved_b();
    let requests = advance_resolver(&mut resolver, &workspace);

    assert_eq!(requests, [ResourceRequest::Read(create_uri("/b.src"))]);
}

#[test]
fn should_resolve_the_includes_of_the_set_text() {
    let (workspace, mut resolver) = create_resolver_with_completed_b_read();
    let resolution = resolver.advance(&workspace);

    assert_eq!(resolution, Resolution::Complete);
}

#[test]
fn should_record_dependents_of_the_set_text() {
    let (workspace, mut resolver) = create_resolver_with_completed_b_read();

    resolver.advance(&workspace);

    let [of_a, of_b] =
        [create_uri("/a.src"), create_uri("/b.src")].map(|uri| workspace.dependents(&uri));

    assert_eq!(of_a, [create_uri("/main.src")]);
    assert_eq!(of_b, [create_uri("/a.src")]);
}

#[test]
fn should_drop_a_read_for_an_include_no_longer_walked() {
    let (mut workspace, mut resolver) = create_resolver_with_pending_a_read_after_main_edit();

    resolver.process_responses(&mut workspace, vec![create_content_response("x = 1")]);
    assert!(
        workspace.file(&create_uri("/a.src")).is_none(),
        "the answer for the old include is dropped"
    );
}

#[test]
fn should_restart_the_walk_when_a_walked_file_changes() {
    let (workspace, mut resolver) = create_resolver_with_completed_a_read_after_main_edit();
    let requests = advance_resolver(&mut resolver, &workspace);

    assert_eq!(requests, [create_relative_request("/main.src", "c.src")]);
}

#[test]
fn should_ask_to_read_an_include_of_the_restarted_walk() {
    let (workspace, mut resolver) = create_resolver_with_resolved_c();
    let requests = advance_resolver(&mut resolver, &workspace);

    assert_eq!(requests, [ResourceRequest::Read(create_uri("/c.src"))]);
}

#[test]
fn should_resolve_the_restarted_walk() {
    let (workspace, mut resolver) = create_resolver_with_completed_c_read();
    let resolution = resolver.advance(&workspace);

    assert_eq!(resolution, Resolution::Complete);
}

#[test]
fn should_record_dependents_of_the_restarted_walk() {
    let (workspace, mut resolver) = create_resolver_with_completed_c_read();

    resolver.advance(&workspace);

    let dependents = workspace.dependents(&create_uri("/c.src"));

    assert_eq!(dependents, [create_uri("/main.src")]);
}

#[test]
fn should_have_no_version_for_an_unknown_file() {
    let workspace = Workspace::new(create_options(Dialect::Greybel));
    let version = workspace.version(&create_uri("/main.src"));

    assert_eq!(version, None);
}

#[test]
fn should_start_the_version_at_zero() {
    let mut workspace = Workspace::new(create_options(Dialect::Greybel));

    workspace.set_file(&create_uri("/main.src"), "x = 1");

    let version = workspace.version(&create_uri("/main.src"));

    assert_eq!(version, Some(0));
}

#[test]
fn should_keep_the_version_when_the_text_is_the_same() {
    let mut workspace = Workspace::new(create_options(Dialect::Greybel));

    workspace.set_file(&create_uri("/main.src"), "x = 1");
    workspace.set_file(&create_uri("/main.src"), "x = 1");

    let version = workspace.version(&create_uri("/main.src"));

    assert_eq!(version, Some(0), "the same text is no change");
}

#[test]
fn should_count_up_the_version_on_a_text_change() {
    let workspace = create_workspace_with_two_edits();
    let version = workspace.version(&create_uri("/main.src"));

    assert_eq!(version, Some(1));
}

#[test]
fn should_report_the_removal_of_a_known_file() {
    let mut workspace = create_workspace_with_two_edits();
    let is_removed = workspace.remove_file(&create_uri("/main.src"));

    assert!(is_removed);
}

#[test]
fn should_count_a_removal_as_a_text_change() {
    let mut workspace = create_workspace_with_two_edits();

    workspace.remove_file(&create_uri("/main.src"));

    let version = workspace.version(&create_uri("/main.src"));

    assert_eq!(version, Some(2));
}

#[test]
fn should_report_no_removal_of_an_unknown_file() {
    let mut workspace = create_workspace_with_two_edits();

    workspace.remove_file(&create_uri("/main.src"));

    let is_removed = workspace.remove_file(&create_uri("/missing.src"));

    assert!(!is_removed);
}

#[test]
fn should_record_an_unknown_removed_file_as_missing() {
    let mut workspace = create_workspace_with_two_edits();

    workspace.remove_file(&create_uri("/missing.src"));

    let has_file = workspace.file(&create_uri("/missing.src")).is_some();
    let text = workspace.text(&create_uri("/missing.src"));

    assert_eq!((has_file, text), (true, None));
}

#[test]
fn should_record_the_includer_as_a_dependent() {
    let workspace = create_workspace_with_include_a();
    let dependents = workspace.dependents(&create_uri("/a.src"));

    assert_eq!(dependents, [create_uri("/main.src")]);
}

#[test]
fn should_end_the_dependency_when_the_include_line_is_removed() {
    let workspace = create_workspace_without_include();
    let dependents = workspace.dependents(&create_uri("/a.src"));

    assert!(dependents.is_empty());
}

#[test]
fn should_restore_the_dependency_with_the_include_line() {
    let workspace = create_workspace_with_restored_include();
    let dependents = workspace.dependents(&create_uri("/a.src"));

    assert_eq!(dependents, [create_uri("/main.src")]);
}

#[test]
fn should_end_the_dependencies_of_a_removed_file() {
    let mut workspace = create_workspace_with_restored_include();

    workspace.remove_file(&create_uri("/main.src"));

    let dependents = workspace.dependents(&create_uri("/a.src"));

    assert!(dependents.is_empty(), "a removed file depends on nothing");
}

#[test]
fn should_read_an_entry_not_in_the_workspace_first() {
    let provider =
        create_recording_provider(&[("/main.src", "#include \"a\""), ("/a.src", "x = 1")]);
    let mut workspace = Workspace::new(create_options(Dialect::Greybel));

    workspace
        .load(&create_uri("/main.src"), &provider)
        .expect("loads");
    assert_eq!(
        provider.take(),
        ["read /main.src", "relative /main.src a", "read /a.src"]
    );

    let main = workspace.file(&create_uri("/main.src")).expect("read");

    assert_eq!(main.uri(workspace.db()).to_string(), "memory:///main.src");
}

#[test]
fn should_read_a_type_include_without_adding_it_to_the_graph() {
    let provider = create_recording_provider(TYPE_INCLUDE);

    let graph: ModuleGraph = ModuleGraph::load(
        &create_uri("/main.src"),
        &create_options(Dialect::Greybel),
        &provider,
    )
    .expect("loads");

    let mut reads: Vec<String> = provider
        .take()
        .into_iter()
        .filter(|call| call.starts_with("read"))
        .collect();

    reads.sort();
    assert_eq!(reads, ["read /a.src", "read /main.src", "read /types.src"]);
    assert_eq!(
        format_graph_outline(&graph),
        [
            "/main.src ModuleId(0) [ModuleId(1)]",
            "/a.src ModuleId(1) []"
        ]
    );
}
