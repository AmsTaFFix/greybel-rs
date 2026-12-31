use crate::support::Project;

#[test]
fn should_list_and_delete_worlds_through_the_daemon() {
    let project = Project::new(&[]);
    let worlds = project.path("worlds");
    let empty = project.run_in_machine_world(&["world", "list", "--json"], &worlds);

    assert!(empty.success(), "{empty:?}");
    assert_eq!(empty.stdout().trim(), "[]");

    let locate_result =
        project.run_in_machine_world(&["world", "locate", "--seed", "alpha"], &worlds);

    assert!(locate_result.success(), "{locate_result:?}");

    let list_result = project.run_in_machine_world(&["world", "list", "--json"], &worlds);

    assert!(list_result.success(), "{list_result:?}");

    let entries: serde_json::Value =
        serde_json::from_str(list_result.stdout().trim()).expect("the world list is JSON");

    assert_eq!(entries.as_array().expect("an array").len(), 1);
    assert_eq!(entries[0]["seed"], "alpha");
    assert!(
        entries[0]["file"]
            .as_str()
            .expect("a file")
            .ends_with(".db")
    );
    assert!(
        entries[0]["size"]
            .as_str()
            .expect("a size")
            .parse::<u64>()
            .expect("a numeric size")
            > 0
    );

    let delete_failure =
        project.run_in_machine_world(&["world", "delete", "--seed", "alpha"], &worlds);

    assert!(!delete_failure.success(), "{delete_failure:?}");
    assert!(
        delete_failure.stderr().contains("--stop"),
        "{delete_failure:?}"
    );

    let table = project.run_in_machine_world(&["world", "list"], &worlds);

    assert!(table.success(), "{table:?}");
    assert!(table.stdout().contains("alpha"), "{table:?}");
    assert!(table.stdout().contains("yes"), "{table:?}");

    let delete_result =
        project.run_in_machine_world(&["world", "delete", "--seed", "alpha", "--stop"], &worlds);

    assert!(delete_result.success(), "{delete_result:?}");

    let empty = project.run_in_machine_world(&["world", "list", "--json"], &worlds);

    assert!(empty.success(), "{empty:?}");
    assert_eq!(empty.stdout().trim(), "[]");
}

#[test]
fn should_save_worlds_in_a_relative_folder_of_the_commands_folder() {
    let project = Project::new(&[]);
    let client = project.path("client");
    let count_worlds = |folder: &str| {
        std::fs::read_dir(client.join(folder)).map_or(0, |entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| {
                    entry
                        .path()
                        .extension()
                        .is_some_and(|extension| extension == "db")
                })
                .count()
        })
    };

    std::fs::create_dir_all(&client).expect("the client folder");

    let start = project.run_in_machine_world_from(
        &project.folder,
        &["world", "list", "--json"],
        Some(&project.path("worlds").display().to_string()),
    );

    assert!(start.success(), "{start:?}");

    let option = project.run_in_machine_world_from(
        &client,
        &[
            "world",
            "locate",
            "--seed",
            "alpha",
            "--worlds",
            "option-worlds",
        ],
        None,
    );
    let variable = project.run_in_machine_world_from(
        &client,
        &["world", "locate", "--seed", "beta"],
        Some("variable-worlds"),
    );
    let doctor = project.run_in_machine_world_from(
        &client,
        &[
            "mcp",
            "--worlds",
            "option-worlds",
            "call",
            "doctor",
            &serde_json::json!({ "game": project.path("game") }).to_string(),
        ],
        None,
    );

    assert!(option.success(), "{option:?}");
    assert!(variable.success(), "{variable:?}");
    assert_eq!(
        (
            count_worlds("option-worlds"),
            count_worlds("variable-worlds")
        ),
        (1, 1)
    );

    // The command's current folder resolves macOS's `/var` link as `canonicalize` does, but lacks the `\\?\` prefix
    // `canonicalize` adds on Windows.
    let client_folder = client.canonicalize().expect("the client folder");
    let worlds_detail = format!(
        "the worlds folder {} (--worlds).",
        client_folder
            .join("option-worlds")
            .display()
            .to_string()
            .trim_start_matches(r"\\?\")
    );
    let report: serde_json::Value =
        serde_json::from_str(&doctor.stdout()).expect("the doctor's report is JSON");

    assert!(
        report["checks"]
            .as_array()
            .expect("the report's checks")
            .iter()
            .filter_map(|check| check["detail"].as_str())
            .any(|detail| detail.contains(&worlds_detail)),
        "{doctor:?}"
    );

    let _ = project.run_in_machine_world_from(
        &project.folder,
        &[
            "world",
            "delete",
            "--seed",
            "alpha",
            "--stop",
            "--worlds",
            "client/option-worlds",
        ],
        None,
    );
    let _ = project.run_in_machine_world_from(
        &project.folder,
        &[
            "world",
            "delete",
            "--seed",
            "beta",
            "--stop",
            "--worlds",
            "client/variable-worlds",
        ],
        None,
    );
}
