use greybel_project::{BaseManifest, Manifest};

#[test]
fn should_write_the_entries_and_the_seed() {
    let base = BaseManifest::new(vec!["main.src".to_owned()]);

    assert_eq!(
        base.text(),
        "{\n  \"entries\": [\n    \"main.src\"\n  ],\n  \"run\": {\n    \"seed\": \"test\"\n  }\n}\n"
    );
}

#[test]
fn should_read_back_as_its_manifest() {
    let base = BaseManifest::new(vec!["src/app.src".to_owned()]);
    let manifest = Manifest::parse(&base.text()).expect("a manifest");

    assert_eq!(manifest, base.manifest());
    assert_eq!(manifest.entries, ["src/app.src"]);
}

#[test]
fn should_take_main_with_an_import_extension_as_the_entry() {
    assert_eq!(
        BaseManifest::detect_entry(["lib.src", "main.gs", "README.md"]),
        Some("main.gs".to_owned())
    );
    assert_eq!(
        BaseManifest::detect_entry(["main.ms", "main.src"]),
        Some("main.src".to_owned())
    );
}

#[test]
fn should_take_the_only_source_file_as_the_entry() {
    assert_eq!(
        BaseManifest::detect_entry(["tool.src", "notes.txt", ".src"]),
        Some("tool.src".to_owned())
    );
}

#[test]
fn should_find_no_entry_among_several_source_files_without_main() {
    assert_eq!(BaseManifest::detect_entry(["a.src", "b.src"]), None);
    assert_eq!(BaseManifest::detect_entry(["README.md"]), None);
}
