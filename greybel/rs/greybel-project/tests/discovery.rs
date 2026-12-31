use std::collections::BTreeMap;

use greybel_documents::Uri;
use greybel_project::{OpenOptions, Project};

use crate::support::files::FileTable;

#[test]
fn should_look_for_greybel_json_from_the_documents_folder_up() {
    let locations: Vec<String> =
        Project::find_manifest_locations(&Uri::file("/work/game/src/main.src"))
            .iter()
            .map(Uri::slash_fs_path)
            .collect();

    assert_eq!(
        locations,
        [
            "/work/game/src/greybel.json",
            "/work/game/greybel.json",
            "/work/greybel.json",
            "/greybel.json"
        ]
    );
}

#[test]
fn should_take_the_nearest_greybel_json() {
    let files = BTreeMap::from([
        ("/work/game/greybel.json", r#"{ "strictMode": true }"#),
        ("/work/greybel.json", r#"{ "extensions": ["gs"] }"#),
    ]);
    let project = FileTable(&files)
        .open("/work/game/src/main.src")
        .expect("a project");

    assert_eq!(
        project.root.map(|root| root.slash_fs_path()).as_deref(),
        Some("/work/game")
    );
    assert!(project.manifest.source.strict_mode);
    assert_eq!(project.manifest.source.extensions, ["src", "gs", "ms"]);
}

#[test]
fn should_have_the_defaults_without_greybel_json() {
    let project = FileTable(&BTreeMap::new())
        .open("/work/main.src")
        .expect("a project");

    assert_eq!(project.manifest, greybel_project::Manifest::default());
    assert_eq!(project.root, None);
    assert_eq!(project.folder, Uri::file("/work"));
}

#[test]
fn should_report_a_greybel_json_it_cant_read() {
    let error = FileTable(&BTreeMap::from([(
        "/work/greybel.json",
        r#"{ "strict": true }"#,
    )]))
    .open("/work/main.src")
    .expect_err("an unknown setting");

    assert_eq!(
        error.to_string(),
        "file:///work/greybel.json: `strict` at line 1, column 3: `strict` isn't a field of `Manifest`"
    );
}

#[test]
fn should_report_a_path_separated_by_backslashes() {
    let error = FileTable(&BTreeMap::from([(
        "/work/greybel.json",
        r#"{ "build": { "assets": { "files": ["maps\\*.txt"] } } }"#,
    )]))
    .open("/work/main.src")
    .expect_err("a backslash");

    assert_eq!(
        error.to_string(),
        r#"file:///work/greybel.json: build.assets.files[0] "maps\*.txt": greybel.json paths are separated by "/", also on Windows"#
    );
}

#[test]
fn should_report_a_pack_module_separated_by_backslashes() {
    let error = FileTable(&BTreeMap::from([(
        "/work/greybel.json",
        r#"{ "build": { "pack": [{ "files": ["art/*.png"], "palette": "art/palette.txt", "output": "art.pak", "module": "src\\art.src" }] } }"#,
    )]))
    .open("/work/main.src")
    .expect_err("a backslash");

    assert_eq!(
        error.to_string(),
        r#"file:///work/greybel.json: build.pack[0].module "src\art.src": greybel.json paths are separated by "/", also on Windows"#
    );
}

#[test]
fn should_report_a_path_on_a_drive_in_a_profile() {
    let error = FileTable(&BTreeMap::from([(
        "/work/greybel.json",
        r#"{ "profiles": { "release": { "build": { "output": "D:/out" } } } }"#,
    )]))
    .open("/work/main.src")
    .expect_err("a drive");

    assert_eq!(
        error.to_string(),
        r#"file:///work/greybel.json: profiles.release.build.output "D:/out": greybel.json paths are relative to the project folder, without a drive letter"#
    );
}

#[test]
fn should_resolve_entries_in_the_projects_folder() {
    let files = BTreeMap::from([(
        "/work/greybel.json",
        r#"{ "entries": ["src/main.src", "/abs.src"] }"#,
    )]);
    let project = FileTable(&files).open("/work/main.src").expect("a project");

    assert_eq!(
        project
            .entries()
            .iter()
            .map(Uri::slash_fs_path)
            .collect::<Vec<_>>(),
        ["/work/src/main.src", "/abs.src"]
    );
}

#[test]
fn should_read_variable_files_in_the_opening_folder_without_greybel_json() {
    let files = BTreeMap::from([("/elsewhere/.env", "A=1\n")]);
    let project = Project::open(
        &Uri::file("/work/main.src"),
        OpenOptions {
            folder: &Uri::file("/elsewhere"),
            profile: None,
            read: FileTable(&files).reader(),
        },
    )
    .expect("a project");

    assert_eq!(
        project.build_variables,
        BTreeMap::from([("A".to_owned(), "1".to_owned())])
    );
}

#[test]
fn should_read_variables_from_files_then_values_in_the_projects_folder() {
    let files = BTreeMap::from([
        (
            "/work/greybel.json",
            r#"{ "build": { "variables": { "files": ["a.env", "missing.env", "b.env", "/etc/c.env"], "values": { "B": "value" } } } }"#,
        ),
        ("/work/a.env", "# a comment\nA=1\nB=from a\n\nEMPTY=\n"),
        ("/work/b.env", "A=2\n"),
        ("/etc/c.env", "C=3\n"),
    ]);
    let project = FileTable(&files).open("/work/main.src").expect("a project");

    assert_eq!(
        project.build_variables,
        BTreeMap::from([
            ("A".to_owned(), "2".to_owned()),
            ("B".to_owned(), "value".to_owned()),
            ("C".to_owned(), "3".to_owned()),
        ])
    );
    assert_eq!(project.run_variables, BTreeMap::new());
}
