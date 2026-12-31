use serde_json::{Value, json};

use crate::support::{Client, create_options, run};

#[test]
fn should_list_every_chapter_of_guide_json() {
    let guide: Value = serde_json::from_str(
        &std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ts/greybel-api-reference-web/guide/guide.json"
        ))
        .expect("guide.json"),
    )
    .expect("JSON");
    let chapters: Vec<String> = guide["chapters"]
        .as_array()
        .expect("chapters")
        .iter()
        .map(|file| {
            let file = file.as_str().expect("a file");

            file["chapters/".len()..file.len() - ".md".len()].to_owned()
        })
        .collect();

    run(async {
        let mut client = Client::connect(create_options()).await;

        let (contents, _) = client.call("guide_read", json!({})).await;

        let chapter_ids: Vec<&str> = contents
            .lines()
            .skip(1)
            .map(|line| line.split(' ').next().unwrap_or_default())
            .collect();

        assert_eq!(chapter_ids, chapters, "{contents}");
    });
}

#[test]
fn should_find_and_read_a_section() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (search_result, _) = client
            .call("guide_search", json!({ "query": "recursive base case" }))
            .await;
        let (section, _) = client
            .call(
                "guide_read",
                json!({ "chapter": "Functions", "section": "recursion" }),
            )
            .await;
        let (error, is_error) = client
            .call("guide_read", json!({ "chapter": "nothing" }))
            .await;

        assert!(
            search_result.starts_with("functions > Recursion: "),
            "{search_result}"
        );
        assert!(section.starts_with("## Recursion\n"), "{section}");
        assert!(!section.contains("## Nested functions"), "{section}");
        assert!(is_error, "{error}");
    });
}

#[test]
fn should_find_the_terminal_rich_text_tag_reference() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        for word in [
            "cspace",
            "voffset",
            "mark",
            "pos",
            "line-height",
            "size",
            "color",
        ] {
            let (result, is_error) = client.call("guide_search", json!({ "query": word })).await;

            assert!(!is_error, "{result}");
            assert!(
                result.contains("greyscript > Rich-text tags:"),
                "{word}: {result}"
            );
        }
    });
}

#[test]
fn should_rank_sections_by_the_searched_words_they_contain() {
    run(async {
        let mut client = Client::connect(create_options()).await;

        let (partial_match_text, _) = client
            .call(
                "guide_search",
                json!({ "query": "recursive base case zzzunknownword" }),
            )
            .await;
        let (no_match_text, _) = client
            .call("guide_search", json!({ "query": "zzzunknownword" }))
            .await;

        assert!(
            partial_match_text.starts_with(
                "No section contains every word; these contain the most.\nfunctions > Recursion: "
            ),
            "{partial_match_text}"
        );
        assert_eq!(
            no_match_text,
            "No guide section contains these words; try other words."
        );
    });
}

#[test]
fn should_find_and_read_the_terminal_extension_chapter() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (search_result, is_search_error) = client
            .call("guide_search", json!({ "query": "macOS covered window" }))
            .await;
        let (section, is_read_error) = client
            .call(
                "guide_read",
                json!({ "chapter": "terminal-extension", "section": "Turning it on and off" }),
            )
            .await;

        assert!(!is_search_error, "{search_result}");
        assert!(
            search_result.starts_with("terminal-extension > Covered windows on macOS: "),
            "{search_result}"
        );
        assert!(!is_read_error, "{section}");
        assert!(section.contains("`run.features`"), "{section}");
    });
}

#[test]
fn should_read_a_section_without_its_chapter() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (section, is_section_error) = client
            .call("guide_read", json!({ "section": "Terminal output" }))
            .await;
        let (missing, is_missing_error) = client
            .call("guide_read", json!({ "section": "No such heading" }))
            .await;

        assert!(!is_section_error, "{section}");
        assert!(section.starts_with("## Terminal output"), "{section}");
        assert!(is_missing_error, "{missing}");
        assert!(missing.starts_with("No chapter has a section"), "{missing}");
    });
}

#[test]
fn should_read_a_section_by_guide_search_path() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (section, is_error) = client
            .call(
                "guide_read",
                json!({ "section": "greyscript > Terminal output" }),
            )
            .await;

        assert!(!is_error, "{section}");
        assert!(section.starts_with("## Terminal output"), "{section}");
    });
}

#[test]
fn should_run_the_script_window_examples() {
    let chapter = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../ts/greybel-api-reference-web/guide/chapters/script-windows.md"
    ));
    let find_example = |marker: &str| {
        chapter
            .split("```\n")
            .find(|block| block.contains(marker) && block.contains("w.show"))
            .unwrap_or_else(|| panic!("the example with {marker}"))
            .to_owned()
    };
    let cases = [
        json!({
            "code": find_example("get_shell(event.values.user"),
            "cases": [{
                "name": "login",
                "window_events": [
                    {"set": {"user": "root", "pass": "wrong"}, "at_wait": 1},
                    {"click": "ok", "at_wait": 1},
                    {"set": {"user": ""}, "at_wait": 2},
                    {"submit": "pass", "at_wait": 2},
                    {"click": "cancel", "at_wait": 3}
                ],
                "excludes": ["Signed in", "rror"],
                "expected_window": {"title": "Sign in", "contains": ["Enter a user name."], "closed": true},
                "expected_events": [
                    {"type": "click", "id": "ok"},
                    {"type": "submit", "id": "pass"},
                    {"type": "click", "id": "cancel"}
                ]
            }]
        }),
        json!({
            "code": find_example("show_folder"),
            "cases": [{
                "name": "files",
                "window_events": [
                    {"change": "folder", "value": 2, "at_wait": 1},
                    {"change": "files", "value": 0, "at_wait": 2},
                    {"click": "open", "at_wait": 3}
                ],
                "contains": ["Open /etc/"],
                "excludes": ["rror"],
                "expected_window": {"title": "Files", "values": {"folder": "2", "files": "0"}, "closed": true},
                "expected_events": [
                    {"type": "change", "id": "folder"},
                    {"type": "change", "id": "files"},
                    {"type": "click", "id": "open"}
                ]
            }]
        }),
        json!({
            "code": find_example("poll_event"),
            "cases": [{
                "name": "polling",
                "window_events": [{"click": "stop", "at_seconds": 1}],
                "window_events_from": "window",
                "excludes": ["rror"],
                "expected_window": {"title": "Scan", "closed": true},
                "expected_events": [{"type": "click", "id": "stop"}]
            }]
        }),
    ];

    run(async {
        let mut client = Client::connect(create_options()).await;

        for case in cases {
            let (text, is_error) = client.call("run_tests", case).await;

            assert!(!is_error, "{text}");
            assert!(text.starts_with("1 of 1 cases passed.\n"), "{text}");
        }
    });
}

#[test]
fn should_check_the_script_window_examples_without_problems() {
    let chapter = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../ts/greybel-api-reference-web/guide/chapters/script-windows.md"
    ));
    let examples: Vec<&str> = chapter
        .split("```\n")
        .filter(|block| block.contains("w.show"))
        .collect();

    assert_eq!(examples.len(), 3);

    run(async {
        let mut client = Client::connect(create_options()).await;

        for code in examples {
            let (text, is_error) = client.call("check", json!({ "code": code })).await;

            assert!(!is_error, "{text}");
            assert_eq!(text, "No problems found.");
        }
    });
}
