use greybel_project::BaseManifest;

use crate::support::Project;

#[test]
fn should_create_greybel_json_with_main_as_the_entry() {
    let project = Project::new(&[("main.src", ""), ("lib.src", "")]);
    let run = project.run(&["init"], "");

    assert!(run.success(), "{run:?}");
    assert!(
        run.stdout()
            .ends_with("greybel.json with the entry main.src.\n"),
        "{run:?}"
    );
    assert_eq!(
        project.read("greybel.json"),
        BaseManifest::new(vec!["main.src".to_owned()]).text()
    );
}

#[test]
fn should_take_the_only_source_file_of_the_folder_as_the_entry() {
    let project = Project::new(&[("tool/scan.src", ""), ("tool/notes.txt", "")]);
    let run = project.run(&["init", "tool"], "");

    assert!(run.success(), "{run:?}");
    assert_eq!(
        project.read_manifest("tool/greybel.json").entries,
        ["scan.src"]
    );
}

#[test]
fn should_use_the_entries_given() {
    let project = Project::new(&[("src/a.src", ""), ("src/b.src", "")]);
    let run = project.run(
        &["init", "--entry", "src/a.src", "--entry", "src/b.src"],
        "",
    );

    assert!(run.success(), "{run:?}");
    assert_eq!(
        project.read_manifest("greybel.json").entries,
        ["src/a.src", "src/b.src"]
    );
}

#[test]
fn should_refuse_an_entry_that_is_not_a_file() {
    let project = Project::new(&[]);
    let run = project.run(&["init", "--entry", "missing.src"], "");

    assert!(!run.success(), "{run:?}");
    assert!(
        run.stderr()
            .contains("the entry missing.src isn't a file in"),
        "{run:?}"
    );
    assert!(!project.path("greybel.json").exists());
}

#[test]
fn should_create_greybel_json_without_an_entry_when_none_is_clear() {
    let project = Project::new(&[("a.src", ""), ("b.src", "")]);
    let run = project.run(&["init"], "");

    assert!(run.success(), "{run:?}");
    assert!(run.stdout().contains("without an entry"), "{run:?}");
    assert!(project.read_manifest("greybel.json").entries.is_empty());
}

#[test]
fn should_replace_existing_greybel_json_only_with_force() {
    let project = Project::new(&[("main.src", ""), ("greybel.json", "{}")]);
    let refusal = project.run(&["init"], "");

    assert!(!refusal.success(), "{refusal:?}");
    assert!(
        refusal
            .stderr()
            .contains("already exists; add --force to replace it"),
        "{refusal:?}"
    );
    assert_eq!(project.read("greybel.json"), "{}");

    let replacement = project.run(&["init", "--force"], "");

    assert!(replacement.success(), "{replacement:?}");
    assert_eq!(project.read_manifest("greybel.json").entries, ["main.src"]);
}
