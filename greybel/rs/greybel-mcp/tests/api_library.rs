use serde_json::json;

use crate::support::{Client, create_options, run};

#[test]
fn should_find_and_read_greybel_library_modules_in_the_api_reference() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (matches, _) = client
            .call("api_search", json!({ "query": "Image.columns" }))
            .await;
        let (function, is_function_error) = client
            .call("api_reference", json!({ "name": "scene.Image.columns" }))
            .await;
        let (page, is_page_error) = client
            .call("api_reference", json!({ "name": "greybel:terminal" }))
            .await;
        let (codec, _) = client.call("api_search", json!({ "query": "codec" })).await;
        let (palette, is_palette_error) = client
            .call("api_reference", json!({ "name": "scene.palette" }))
            .await;
        let (image, is_image_error) = client
            .call("api_reference", json!({ "name": "scene.Image" }))
            .await;
        let (scene_type, is_scene_type_error) = client
            .call("api_reference", json!({ "name": "Scene.show" }))
            .await;
        let (inheritance, is_inheritance_error) = client
            .call("api_reference", json!({ "name": "scene.Space.fade" }))
            .await;
        let (failure, is_failure_error) = client
            .call("api_reference", json!({ "name": "CommandFailure" }))
            .await;
        let (failures, is_failures_error) = client
            .call("api_reference", json!({ "name": "TerminalState.failures" }))
            .await;
        let (failure_matches, _) = client
            .call("api_search", json!({ "query": "CommandFailure" }))
            .await;

        assert_eq!(matches, "Image.columns\n");
        assert!(!is_function_error, "{function}");
        assert!(
            function
                .starts_with("## `Image.columns(source: Image, columns: list<ImageColumn>): null`"),
            "{function}"
        );
        assert!(!is_page_error, "{page}");
        assert!(page.starts_with("# greybel:terminal\n"), "{page}");
        assert!(
            page.contains("## `term.size(): TerminalSize | null`"),
            "{page}"
        );
        assert!(
            page.contains("# TerminalSize\n") && page.contains("Pixels."),
            "{page}"
        );
        assert_eq!(codec, "No API types or members match.");
        assert!(!is_palette_error, "{palette}");
        assert!(palette.starts_with("## `scene.palette("), "{palette}");
        assert!(!is_image_error, "{image}");
        assert!(image.starts_with("# Image\n"), "{image}");
        assert!(!is_scene_type_error, "{scene_type}");
        assert!(scene_type.starts_with("## `Scene.show("), "{scene_type}");
        assert!(!is_inheritance_error, "{inheritance}");
        assert!(inheritance.starts_with("## `World.fade("), "{inheritance}");
        assert!(!is_failure_error, "{failure}");
        assert!(failure.starts_with("# CommandFailure\n"), "{failure}");
        assert!(
            failure.contains("kind") && failure.contains("\"span_batch\""),
            "{failure}"
        );
        assert!(!is_failures_error, "{failures}");
        assert!(failures.contains("list<CommandFailure>"), "{failures}");
        assert!(failures.contains("full message"), "{failures}");
        assert!(
            failure_matches.contains("CommandFailure"),
            "{failure_matches}"
        );
    });
}

#[test]
fn should_find_and_read_the_internal_types_that_library_signatures_name() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (entry, is_entry_error) = client
            .call("api_reference", json!({ "name": "KeyHistoryEntry" }))
            .await;
        let (age, is_age_error) = client
            .call("api_reference", json!({ "name": "KeyHistoryEntry.age" }))
            .await;
        let (matches, _) = client
            .call("api_search", json!({ "query": "KeyHistory" }))
            .await;
        let (util, _) = client
            .call("api_reference", json!({ "name": "greybel:util" }))
            .await;

        assert!(!is_entry_error, "{entry}");
        assert!(entry.starts_with("# KeyHistoryEntry\n"), "{entry}");
        assert!(
            entry.contains("## `KeyHistoryEntry.key: string`"),
            "{entry}"
        );
        assert!(entry.contains("\"LeftArrow\""), "{entry}");
        assert!(!is_age_error, "{age}");
        assert!(age.contains("Milliseconds between the press"), "{age}");
        assert!(matches.contains("type KeyHistoryEntry\n"), "{matches}");
        assert!(util.contains("# KeyHistoryEntry\n"), "{util}");
    });
}

#[test]
fn should_say_that_a_key_history_age_ends_at_the_snapshot() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (history, _) = client
            .call("api_reference", json!({ "name": "greybel.key_history" }))
            .await;
        let (age, _) = client
            .call("api_reference", json!({ "name": "KeyHistoryEntry.age" }))
            .await;

        assert!(!history.contains("ms ago"), "{history}");
        assert!(
            history.contains("press.age + \" ms before its snapshot\""),
            "{history}"
        );
        assert!(history.contains("250 ms after it was taken"), "{history}");
        assert!(age.contains("250 ms later"), "{age}");
    });
}
