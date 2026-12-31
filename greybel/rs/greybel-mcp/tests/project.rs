use serde_json::json;

use crate::support::code::create_project_from_files;
use crate::support::project::MANIFEST;
use crate::support::{Client, create_options, run};

#[test]
fn should_run_the_chosen_entry_of_a_project() {
    run(async {
        let folder = create_project_from_files(
            "entries",
            &[
                ("greybel.json", MANIFEST),
                ("src/server.src", "print(\"server\")"),
                ("src/client.src", "print(\"client\")"),
            ],
        );
        let project = folder.display().to_string();
        let mut client = Client::connect(create_options()).await;

        let (by_name_output, _) = client
            .call("run", json!({ "project": project, "entry": "client.src" }))
            .await;
        let (as_listed_output, _) = client
            .call(
                "run",
                json!({ "project": project, "entry": "src/server.src" }),
            )
            .await;
        let (windows_output, _) = client
            .call(
                "run",
                json!({ "project": project, "entry": ".\\src\\server.src" }),
            )
            .await;
        let (choice, is_choice_error) = client.call("run", json!({ "project": project })).await;
        let (unknown_entry_error, is_unknown_entry_error) = client
            .call("run", json!({ "project": project, "entry": "admin.src" }))
            .await;
        let (missing_project_error, is_missing_project_error) = client
            .call("run", json!({ "code": "print 1", "entry": "client.src" }))
            .await;
        let manifest = folder.join("greybel.json").display().to_string();

        assert_eq!(
            (
                by_name_output.as_str(),
                as_listed_output.as_str(),
                windows_output.as_str(),
                choice,
                is_choice_error,
                unknown_entry_error,
                is_unknown_entry_error,
                missing_project_error.as_str(),
                is_missing_project_error
            ),
            (
                "The program completed.\n\nTerminal:\nclient\n",
                "The program completed.\n\nTerminal:\nserver\n",
                "The program completed.\n\nTerminal:\nserver\n",
                format!(
                    "{manifest} has several `entries`; choose one with `entry`: src/server.src, src/client.src."
                ),
                true,
                format!(
                    "{manifest} has no entry `admin.src`; its `entries` are src/server.src, src/client.src."
                ),
                true,
                "`entry` selects an entry of a `project`; give `project` too or use `path`.",
                true
            )
        );
    });
}

#[test]
fn should_build_every_entry_of_a_project() {
    run(async {
        let folder = create_project_from_files(
            "build",
            &[
                ("greybel.json", MANIFEST),
                ("src/server.src", "print(\"server\")"),
                ("src/client.src", "print(\"client\")"),
            ],
        );
        let mut client = Client::connect(create_options()).await;

        let (built_text, is_error) = client
            .call(
                "build",
                json!({ "project": folder.display().to_string(), "installer": false }),
            )
            .await;
        let (refusal_error, is_refusal_error) =
            client.call("build", json!({ "code": "print 1" })).await;

        assert!(!is_error, "{built_text}");
        assert!(
            built_text.contains("server.src") && built_text.contains("client.src"),
            "{built_text}"
        );
        assert_eq!(
            (refusal_error.as_str(), is_refusal_error),
            (
                "This tool takes a file: give `path` or `project` instead of `code`.",
                true
            )
        );
    });
}
