use greybel_documents::ModuleGraph;
use greybel_documents_fs_provider::FsProvider;
use greybel_test_support::editor::documents::{CallRecorder, format_graph_outline};
use greybel_test_support::future::block_on;
use greybel_transpiler::TranspileOptions;

use crate::support::greybel::create_fixtures;

#[test]
fn should_load_the_same_graph_sync_and_async() {
    let options = TranspileOptions::default().load_options();
    let fixtures = create_fixtures();
    let paths: Vec<_> = ["scripts", "special"]
        .into_iter()
        .flat_map(|directory| std::fs::read_dir(fixtures.path().join(directory)).expect("fixtures"))
        .map(|entry| FsProvider::create_uri(&entry.expect("fixture").path()))
        .collect();

    let outcomes: Vec<_> = paths
        .iter()
        .map(|path| {
            let sync_provider = CallRecorder::new(FsProvider::default());
            let sync_result = ModuleGraph::load(path, &options, &sync_provider)
                .map(|graph| format_graph_outline(&graph))
                .map_err(|error| error.to_string());
            let async_provider = CallRecorder::new(FsProvider::default());
            let async_result = block_on(ModuleGraph::load_async(path, &options, &async_provider))
                .map(|graph| format_graph_outline(&graph))
                .map_err(|error| error.to_string());
            let repeated_reads = [
                sync_provider.repeated_reads(),
                async_provider.repeated_reads(),
            ];

            (path, sync_result, async_result, repeated_reads)
        })
        .collect();

    let outcome_count = outcomes.len();

    for (path, sync_result, async_result, repeated_reads) in outcomes {
        assert_eq!(sync_result, async_result, "{path}");
        assert_eq!(
            repeated_reads,
            [Vec::<String>::new(), Vec::new()],
            "{path} read twice"
        );
    }

    assert!(outcome_count > 0);
}
