use std::path::Path;

use serde_json::json;

use crate::support::example::{
    CASES, DOOM, PACK_MODULE, assert_cases_pass, copy_folder, is_combat_case, is_menu_case,
    is_movement_case, list_files, read_all_cases, read_cases,
};
use crate::support::{Client, create_options, run};

#[test]
fn should_check_the_doom_example_without_problems() {
    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client.call("check", json!({ "project": DOOM })).await;

        assert!(!is_error, "{text}");
        assert!(text.starts_with("No problems found."), "{text}");
    });
}

#[test]
fn should_build_the_doom_example_within_the_game_limits() {
    let folder = std::env::temp_dir().join(format!("greybel-mcp-doom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);

    copy_folder(Path::new(DOOM), &folder);

    let _ = std::fs::remove_dir_all(folder.join("build"));

    std::fs::remove_file(folder.join(PACK_MODULE)).expect("removes the module");

    run(async {
        let mut client = Client::connect(create_options()).await;
        let (text, is_error) = client
            .call(
                "build",
                json!({
                    "project": folder.display().to_string(),
                    "output": folder.join("build").display().to_string(),
                }),
            )
            .await;

        assert!(!is_error, "{text}");
        assert!(!text.contains("Warning"), "{text}");
        assert!(folder.join("build/main.src").exists(), "{text}");
        assert!(folder.join("build/installer0.src").exists(), "{text}");

        for path in list_files(&folder.join("build")) {
            let length = std::fs::read_to_string(&path)
                .expect("reads the file")
                .chars()
                .count();

            assert!(length <= 160_000, "{}: {length}", path.display());
        }

        assert_eq!(
            std::fs::read_to_string(folder.join(PACK_MODULE)).expect("the build writes it"),
            std::fs::read_to_string(format!("{DOOM}/{PACK_MODULE}")).expect("checked in"),
            "the checked-in build.pack module differs from the one the build generates"
        );
    });

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_pass_the_doom_example_menu_cases_in_the_simulator() {
    // They share the save file, so they run in one call in the file's order.
    assert_cases_pass(&read_cases(CASES, is_menu_case));
}

#[test]
fn should_pass_the_doom_example_movement_cases_in_the_simulator() {
    assert_cases_pass(&read_cases(CASES, is_movement_case));
}

#[test]
fn should_pass_the_doom_example_combat_cases_in_the_simulator() {
    assert_cases_pass(&read_cases(CASES, is_combat_case));
}

#[test]
fn should_test_every_doom_example_case_in_one_simulator_test() {
    for case in read_all_cases(CASES) {
        let groups = [is_menu_case, is_movement_case, is_combat_case]
            .iter()
            .filter(|is_selected| is_selected(&case))
            .count();

        assert_eq!(groups, 1, "{}", case["name"]);
    }
}
