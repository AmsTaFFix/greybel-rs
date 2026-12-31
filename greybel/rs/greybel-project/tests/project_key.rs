use std::collections::BTreeMap;

use greybel_bundler::AssetBundle;
use greybel_documents::Uri;
use greybel_project::{OpenOptions, Project};

use crate::support::files::FileTable;

const MANIFEST: &str = r#"{
    "entries": ["src/main.src"],
    "build": {
        "assets": { "files": ["assets/**"], "ingameFolder": "game", "bundle": { "module": "src/assets.src" } },
        "variables": { "files": ["renderer.env"] }
    },
    "profiles": { "text": { "build": { "variables": { "files": ["renderer-text.env"] } } } }
}"#;

fn open(
    files: &BTreeMap<&'static str, &'static str>,
    document: &str,
    profile: Option<&str>,
) -> Project {
    let document = Uri::file(document);
    let folder = Uri::file("/elsewhere");

    Project::open(
        &document,
        OpenOptions {
            folder: &folder,
            profile,
            read: FileTable(files).reader(),
        },
    )
    .expect("a project")
}

fn derive_key(root: &str) -> String {
    AssetBundle::create_project_key(&Uri::parse(root).expect("a folder URI"))
}

#[test]
fn should_derive_one_project_key_whatever_the_entry_profile_variables_or_caller() {
    let mut files = BTreeMap::from([
        ("/work/game/greybel.json", MANIFEST),
        ("/work/game/renderer.env", "MODE=scene"),
        ("/work/game/renderer-text.env", "MODE=text"),
    ]);
    let key = derive_key("file:///work/game");
    let mut keys = Vec::new();

    // Records in the game carry the key, so it stays the same from one Greybel version to the next.
    assert_eq!(key, "4Nv8D");

    for document in [
        "/work/game/src/main.src",
        "/work/game/src/code.src",
        "/work/game/tests/case.src",
        "/work/game/greybel.json",
    ] {
        for profile in [None, Some("text")] {
            let project = open(&files, document, profile);
            let root = project.root.as_ref().expect("the greybel.json folder");

            keys.push(derive_key(&root.to_string()));
            keys.push(AssetBundle::create_project_key(&project.folder));
        }
    }

    files.insert("/work/game/renderer.env", "MODE=scene\nSCALE=2");
    keys.push(derive_key(
        &open(&files, "/work/game/src/main.src", None)
            .folder
            .to_string(),
    ));

    for folder in [
        "file:///work/game/",
        "file:///work//game",
        "file:///work/game//",
        "file:///work/game/./",
        "file:///work/game/src/..",
    ] {
        keys.push(derive_key(folder));
    }

    keys.push(AssetBundle::create_project_key(&Uri::file("/work/game")));
    keys.push(AssetBundle::create_project_key(&Uri::file("/work/game/")));

    assert!(keys.iter().all(|other| *other == key), "{key}: {keys:?}");
    assert_ne!(derive_key("file:///work/game/experiments/wt"), key);
}

#[test]
fn should_derive_one_project_key_for_each_spelling_of_a_drive_folder() {
    let key = derive_key("file:///c%3A/work/game");

    for folder in [
        "file:///C:/work/game",
        "file:///c:/work/game/",
        "file:///C%3A/work/game",
    ] {
        assert_eq!(derive_key(folder), key, "{folder}");
    }
}
