use axum::http::StatusCode;
use greybel_editor_service::store::MemoryStore;
use serde_json::json;

use crate::support::{TestService, run};

#[test]
fn should_save_a_workspace_and_load_it_by_its_id() {
    run(async {
        let service = TestService::new(MemoryStore::default(), 30);
        let files = json!({ "main.src": "import_code(\"lib/util.src\")", "lib/util.src": "x = 1", "greybel.json": "{}" });
        let save_response = service
            .post(
                "/workspaces",
                &json!({ "entry": "main.src", "files": files }),
            )
            .await;
        let id = save_response.body["id"].as_str().expect("an id").to_owned();
        let load_response = service.get(&format!("/workspaces/{id}")).await;

        assert_eq!(
            save_response.status,
            StatusCode::OK,
            "{}",
            save_response.body
        );
        assert_eq!(load_response.status, StatusCode::OK);
        assert_eq!(load_response.body["entry"], "main.src");
        assert_eq!(load_response.body["files"], files);
        assert!(load_response.body["createdAt"].is_string());
    });
}

#[test]
fn should_return_the_stored_workspace_for_the_same_files() {
    run(async {
        let store = MemoryStore::default();
        let service = TestService::new(store.clone(), 30);
        let workspace =
            json!({ "entry": "a.src", "files": { "a.src": "print 1", "b.src": "print 2" } });
        let reordered_workspace =
            json!({ "entry": "a.src", "files": { "b.src": "print 2", "a.src": "print 1" } });
        let changed_workspace =
            json!({ "entry": "b.src", "files": { "a.src": "print 1", "b.src": "print 2" } });
        let first = service.post("/workspaces", &workspace).await;
        let second = service.post("/workspaces", &reordered_workspace).await;
        let third = service.post("/workspaces", &changed_workspace).await;

        assert_eq!(first.body["id"], second.body["id"]);
        assert_ne!(first.body["id"], third.body["id"]);
        assert_eq!(store.workspace_count(), 2);
    });
}

#[test]
fn should_reject_invalid_workspaces() {
    run(async {
        let service = TestService::new(MemoryStore::default(), 100);
        let cases = [
            (
                json!({ "entry": "main.src", "files": {} }),
                "`files` at line 1, column 29: fewer bytes, items or entries than the 1 required",
            ),
            (
                json!({ "entry": "main.src", "files": { "../x.src": "", "main.src": "" } }),
                "`files[\"../x.src\"]` at line 1, column 30: doesn't match the pattern",
            ),
            (
                json!({ "entry": "main.src", "files": { "/main.src": "" } }),
                "`files[\"/main.src\"]` at line 1, column 30: doesn't match the pattern",
            ),
            (
                json!({ "entry": "main.src", "files": { "a\\b.src": "", "main.src": "" } }),
                "`files[\"a\\\\b.src\"]` at line 1, column 30: doesn't match the pattern",
            ),
            (
                json!({ "entry": "lib.src", "files": { "main.src": "" } }),
                "The entry \"lib.src\" is not one of the files.",
            ),
            (
                json!({ "entry": "main.src", "files": { "main.src": "x".repeat(1_200_001) } }),
                "more than 1200000 characters",
            ),
        ];

        for (body, message) in cases {
            let response = service.post("/workspaces", &body).await;

            assert_eq!(response.status, StatusCode::BAD_REQUEST, "{body}");
            assert!(
                response.body["message"]
                    .as_str()
                    .unwrap_or_default()
                    .contains(message),
                "{}",
                response.body
            );
        }

        let malformed_response = service
            .post_text("/workspaces", "{".to_owned(), "1.2.3.4")
            .await;

        assert_eq!(malformed_response.status, StatusCode::BAD_REQUEST);
        assert!(malformed_response.body["message"].is_string());
    });
}

#[test]
fn should_answer_404_for_an_unknown_or_malformed_id() {
    run(async {
        let service = TestService::new(MemoryStore::default(), 30);
        let unknown = service
            .get("/workspaces/00000000-0000-4000-8000-000000000000")
            .await;
        let malformed_response = service.get("/workspaces/not-an-id").await;

        assert_eq!(unknown.status, StatusCode::NOT_FOUND);
        assert_eq!(
            unknown.body["message"],
            "There is no workspace with this id."
        );
        assert_eq!(malformed_response.status, StatusCode::NOT_FOUND);
    });
}

#[test]
fn should_take_paths_with_dots_and_non_ascii_folders_but_not_dot_folders() {
    run(async {
        let service = TestService::new(MemoryStore::default(), 100);
        let valid_workspace = json!({
            "entry": "main.src",
            "files": { "main.src": "", "..x.src": "", ".config/a.src": "", "über/ö.src": "", "a/.../b.src": "" }
        });
        let save_response = service.post("/workspaces", &valid_workspace).await;

        assert_eq!(
            save_response.status,
            StatusCode::OK,
            "{}",
            save_response.body
        );

        for path in ["a/./b.src", "a//b.src", "a/", ".", ".."] {
            let body = json!({ "entry": "main.src", "files": { "main.src": "", path: "" } });
            let response = service.post("/workspaces", &body).await;

            assert_eq!(response.status, StatusCode::BAD_REQUEST, "{path}");
        }

        let files: serde_json::Map<String, serde_json::Value> = (0..501)
            .map(|index| (format!("{index}.src"), json!("")))
            .collect();
        let many = service
            .post("/workspaces", &json!({ "entry": "0.src", "files": files }))
            .await;

        assert_eq!(many.status, StatusCode::BAD_REQUEST);
    });
}
