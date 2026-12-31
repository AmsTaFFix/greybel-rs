#![allow(dead_code)]

use greybel_core::{Dialect, ParserOptions};
use greybel_documents::{
    DependencyResolver, DocumentOptions, ModuleGraph, Resolution, ResourceRequest,
    ResourceResponse, SourceFile, Uri, Workspace,
};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_test_support::editor::documents::CallRecorder;

pub fn create_uri(path: &str) -> Uri {
    MemoryProvider::create_uri(path)
}

pub fn create_options(dialect: Dialect) -> DocumentOptions {
    DocumentOptions {
        parser: ParserOptions::new(dialect),
        ..DocumentOptions::default()
    }
}

pub fn create_broken_main_in_unsafe_mode() -> (Workspace, SourceFile) {
    let mut workspace = Workspace::new(DocumentOptions {
        unsafe_mode: true,
        ..create_options(Dialect::Greybel)
    });

    workspace.set_file(&create_uri("/main.src"), "print (\n#include \"a.src\"");

    let file = workspace.file(&create_uri("/main.src")).expect("set");

    (workspace, file)
}

pub fn create_miniscript_main() -> (Workspace, SourceFile) {
    let mut workspace = Workspace::new(create_options(Dialect::MiniScript));

    workspace.set_file(&create_uri("/main.ms"), "x = 1");

    let file = workspace.file(&create_uri("/main.ms")).expect("set");

    (workspace, file)
}

pub fn create_recording_provider(files: &[(&str, &str)]) -> CallRecorder<MemoryProvider> {
    CallRecorder::new(files.iter().copied().collect())
}

pub fn load_graph(files: &[(&str, &str)]) -> Result<ModuleGraph, String> {
    ModuleGraph::load(
        &create_uri("/main.src"),
        &create_options(Dialect::Greybel),
        &create_recording_provider(files),
    )
    .map_err(|error| error.to_string())
}

pub const PROJECT: &[(&str, &str)] = &[
    (
        "/main.src",
        "print #inject \"a.src\";\n#import b from \"b.src\"\n#include \"a.src\"",
    ),
    ("/a.src", "print 1"),
    ("/b.src", "#include \"a.src\""),
];

pub const TYPE_INCLUDE: &[(&str, &str)] = &[
    (
        "/main.src",
        "#include type \"types.src\"\n#include \"a.src\"",
    ),
    ("/types.src", "// @vtype Point\n// @property {number} x"),
    ("/a.src", "print 1"),
];

pub fn advance_resolver(
    resolver: &mut DependencyResolver,
    workspace: &Workspace,
) -> Vec<ResourceRequest> {
    match resolver.advance(workspace) {
        Resolution::Requests(requests) => requests,
        Resolution::Complete => Vec::new(),
    }
}

pub fn create_relative_request(source: &str, target: &str) -> ResourceRequest {
    ResourceRequest::RelativeTo {
        source: create_uri(source),
        target: target.to_owned(),
    }
}

pub fn create_content_response(text: &str) -> ResourceResponse {
    ResourceResponse::Content(Some(text.to_owned()))
}

fn load_workspace(files: &[(&str, &str)]) -> (Workspace, CallRecorder<MemoryProvider>) {
    let provider = create_recording_provider(files);
    let mut workspace = Workspace::new(create_options(Dialect::Greybel));

    workspace
        .load(&create_uri("/main.src"), &provider)
        .expect("loads");

    (workspace, provider)
}

pub fn create_workspace_with_existing_include() -> (Workspace, CallRecorder<MemoryProvider>) {
    let (mut workspace, provider) = load_workspace(&[
        ("/main.src", "#include \"a.src\""),
        ("/a.src", "x = 1"),
        ("/b.src", "y = 2"),
    ]);

    provider.take();
    workspace.set_file(&create_uri("/main.src"), "print 1\n#include \"a.src\"");

    (workspace, provider)
}

pub fn create_workspace_with_added_include() -> (Workspace, CallRecorder<MemoryProvider>) {
    let (mut workspace, provider) = create_workspace_with_existing_include();

    workspace
        .load(&create_uri("/main.src"), &provider)
        .expect("loads");
    provider.take();
    workspace.set_file(
        &create_uri("/main.src"),
        "#include \"a.src\"\n#include \"b.src\"",
    );

    (workspace, provider)
}

pub fn create_reloaded_workspace_with_include() -> (Workspace, CallRecorder<MemoryProvider>) {
    let (mut workspace, provider) = create_workspace_with_added_include();

    workspace
        .load(&create_uri("/main.src"), &provider)
        .expect("loads");
    provider.take();

    (workspace, provider)
}

pub fn create_workspace_with_removed_dependency() -> Workspace {
    let mut workspace = create_workspace_with_include_a();

    workspace.remove_file(&create_uri("/a.src"));

    workspace
}

pub fn create_workspace_with_missing_targets() -> (Workspace, CallRecorder<MemoryProvider>) {
    load_workspace(&[("/main.src", "#include \"a\"\n#include \"b.src\"")])
}

pub fn create_workspace_with_checked_missing_targets() -> (Workspace, CallRecorder<MemoryProvider>)
{
    let (workspace, provider) = create_workspace_with_missing_targets();
    let _ = workspace.module_graph(&create_uri("/main.src"));

    provider.take();

    (workspace, provider)
}

pub fn create_workspace_with_available_targets() -> (Workspace, CallRecorder<MemoryProvider>) {
    let (mut workspace, mut provider) = create_workspace_with_checked_missing_targets();

    workspace
        .load(&create_uri("/main.src"), &provider)
        .expect("loads");
    provider.take();
    provider.inner.insert("/a.src", "x = 1");
    provider.inner.insert("/b.src", "y = 2");
    workspace
        .load(&create_uri("/main.src"), &provider)
        .expect("loads");
    provider.take();

    (workspace, provider)
}

pub fn create_resolver_with_resolved_a() -> (Workspace, DependencyResolver) {
    let mut workspace = Workspace::new(create_options(Dialect::Greybel));

    workspace.set_file(&create_uri("/main.src"), "#include \"a.src\"");

    let mut resolver = DependencyResolver::new(create_uri("/main.src"));

    advance_resolver(&mut resolver, &workspace);
    resolver.process_responses(
        &mut workspace,
        vec![ResourceResponse::Uri(create_uri("/a.src"))],
    );

    (workspace, resolver)
}

pub fn create_resolver_with_pending_a_read() -> (Workspace, DependencyResolver) {
    let (workspace, mut resolver) = create_resolver_with_resolved_a();

    advance_resolver(&mut resolver, &workspace);

    (workspace, resolver)
}

pub fn create_resolver_with_completed_a_read_after_unrelated_change()
-> (Workspace, DependencyResolver) {
    let (mut workspace, mut resolver) = create_resolver_with_pending_a_read();

    workspace.set_file(&create_uri("/other.src"), "z = 3");
    resolver.process_responses(&mut workspace, vec![create_content_response("x = 1")]);

    (workspace, resolver)
}

pub fn create_resolver_with_replaced_a() -> (Workspace, DependencyResolver) {
    let (mut workspace, resolver) = create_resolver_with_pending_a_read();

    workspace.set_file(&create_uri("/a.src"), "#include \"b.src\"");

    (workspace, resolver)
}

pub fn create_resolver_with_stale_a_read() -> (Workspace, DependencyResolver) {
    let (mut workspace, mut resolver) = create_resolver_with_replaced_a();

    resolver.process_responses(&mut workspace, vec![create_content_response("x = 1")]);

    (workspace, resolver)
}

pub fn create_resolver_with_resolved_b() -> (Workspace, DependencyResolver) {
    let (mut workspace, mut resolver) = create_resolver_with_stale_a_read();

    advance_resolver(&mut resolver, &workspace);
    resolver.process_responses(
        &mut workspace,
        vec![ResourceResponse::Uri(create_uri("/b.src"))],
    );

    (workspace, resolver)
}

pub fn create_resolver_with_completed_b_read() -> (Workspace, DependencyResolver) {
    let (mut workspace, mut resolver) = create_resolver_with_resolved_b();

    advance_resolver(&mut resolver, &workspace);
    resolver.process_responses(&mut workspace, vec![create_content_response("y = 2")]);

    (workspace, resolver)
}

pub fn create_resolver_with_pending_a_read_after_main_edit() -> (Workspace, DependencyResolver) {
    let (mut workspace, resolver) = create_resolver_with_pending_a_read();

    workspace.set_file(&create_uri("/main.src"), "#include \"c.src\"");

    (workspace, resolver)
}

pub fn create_resolver_with_completed_a_read_after_main_edit() -> (Workspace, DependencyResolver) {
    let (mut workspace, mut resolver) = create_resolver_with_pending_a_read_after_main_edit();

    resolver.process_responses(&mut workspace, vec![create_content_response("x = 1")]);

    (workspace, resolver)
}

pub fn create_resolver_with_resolved_c() -> (Workspace, DependencyResolver) {
    let (mut workspace, mut resolver) = create_resolver_with_completed_a_read_after_main_edit();

    advance_resolver(&mut resolver, &workspace);
    resolver.process_responses(
        &mut workspace,
        vec![ResourceResponse::Uri(create_uri("/c.src"))],
    );

    (workspace, resolver)
}

pub fn create_resolver_with_completed_c_read() -> (Workspace, DependencyResolver) {
    let (mut workspace, mut resolver) = create_resolver_with_resolved_c();

    advance_resolver(&mut resolver, &workspace);
    resolver.process_responses(&mut workspace, vec![create_content_response("z = 3")]);

    (workspace, resolver)
}

pub fn create_workspace_with_two_edits() -> Workspace {
    let mut workspace = Workspace::new(create_options(Dialect::Greybel));
    let main = create_uri("/main.src");

    workspace.set_file(&main, "x = 1");
    workspace.set_file(&main, "x = 1");
    workspace.set_file(&main, "x = 2");

    workspace
}

pub fn create_workspace_with_include_a() -> Workspace {
    load_workspace(&[("/main.src", "#include \"a.src\""), ("/a.src", "x = 1")]).0
}

pub fn create_workspace_without_include() -> Workspace {
    let mut workspace = create_workspace_with_include_a();

    workspace.set_file(&create_uri("/main.src"), "x = 2");

    workspace
}

pub fn create_workspace_with_restored_include() -> Workspace {
    let mut workspace = create_workspace_without_include();

    workspace.set_file(&create_uri("/main.src"), "#include \"a.src\"");

    workspace
}
