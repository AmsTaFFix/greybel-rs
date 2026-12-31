use greybel_bundler::{
    AssetBundle, AssetError, AssetFile, AssetSelection, BundleLayout, BundleModule,
};
use greybel_documents::Uri;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_test_support::future::poll_ready_output;

const MODULE: &str = "src/assets-bundle.src";

fn create_assets(files: &[(&str, String)]) -> AssetBundle {
    AssetBundle {
        ingame_folder: "/root/assets".to_owned(),
        project_key: AssetBundle::create_project_key(&Uri::memory("/project")),
        files: files
            .iter()
            .map(|(path, content)| AssetFile {
                source: Uri::memory(&format!("/project/{path}")),
                path: (*path).to_owned(),
                content: content.clone(),
            })
            .collect(),
    }
}

fn apply(
    assets: &AssetBundle,
    provider: &MemoryProvider,
) -> Result<(AssetBundle, BundleModule), AssetError> {
    let layout = BundleLayout {
        module: MODULE.to_owned(),
    };

    poll_ready_output(layout.apply(assets, &Uri::memory("/project"), provider))
}

#[test]
fn should_fill_bundle_files_in_path_order_without_splitting_an_asset() {
    let assets = create_assets(&[
        ("maps/b.txt", "b".repeat(100_000)),
        ("maps/a.txt", "a".repeat(50_000)),
        ("maps/c.txt", "\u{1F600}".repeat(30_000)),
    ]);
    let (bundle, module) = apply(&assets, &MemoryProvider::new()).expect("bundles");
    let lengths: Vec<(String, usize)> = bundle
        .files
        .iter()
        .map(|file| (file.path.clone(), file.content.encode_utf16().count()))
        .collect();

    assert_eq!(
        lengths,
        [
            (assets.part_name(1), 150_000),
            (assets.part_name(2), 60_000)
        ]
    );
    assert!(module.content.starts_with(BundleLayout::MARK));
    assert!(
        module
            .content
            .contains("\t\"maps/a.txt\": [0, 0, 50000],\n")
    );
    assert!(
        module
            .content
            .contains("\t\"maps/b.txt\": [0, 50000, 100000],\n")
    );
    assert!(
        module
            .content
            .contains("\t\"maps/c.txt\": [1, 0, 60000],\n")
    );
    assert!(module.content.contains(&format!(
        "\t#envar ASSET_FOLDER + \"{}\",\n",
        assets.part_name(2)
    )));
    assert!(!module.is_current);
}

#[test]
fn should_refuse_to_replace_a_module_without_the_mark() {
    let mut provider = MemoryProvider::new();

    provider.insert("/project/src/assets-bundle.src", "print 1");

    assert_eq!(
        apply(&create_assets(&[("a.txt", "a".to_owned())]), &provider),
        Err(AssetError::UnmarkedModule(MODULE.to_owned()))
    );
}

#[test]
fn should_refuse_an_asset_named_like_a_bundle_file() {
    let path = format!("{}x1.1", AssetBundle::PART_PREFIX);

    assert_eq!(
        apply(
            &create_assets(&[(&path, "a".to_owned())]),
            &MemoryProvider::new()
        ),
        Err(AssetError::ReservedBundleName(path))
    );
}

#[test]
fn should_report_a_module_with_the_generated_content_as_current() {
    let assets = create_assets(&[("a.txt", "a".to_owned())]);
    let (_, module) = apply(&assets, &MemoryProvider::new()).expect("bundles");
    let mut provider = MemoryProvider::new();

    provider.insert("/project/src/assets-bundle.src", &module.content);

    assert!(apply(&assets, &provider).expect("bundles").1.is_current);
}

#[test]
fn should_name_the_record_and_parts_of_each_project_folder_apart() {
    let names = |folder: &str| {
        let assets = AssetBundle {
            project_key: AssetBundle::create_project_key(&Uri::memory(folder)),
            ..create_assets(&[])
        };

        (assets.record_name(), assets.part_name(3))
    };
    let (record, part) = names("/project");
    let key = AssetBundle::create_project_key(&Uri::memory("/project"));

    assert_eq!(
        (record.clone(), part.clone()),
        (
            format!("{}{key}", AssetBundle::RECORD_PREFIX),
            format!("{}{key}.3", AssetBundle::PART_PREFIX)
        )
    );
    assert_eq!(names("/project/"), (record, part));
    assert_ne!(names("/other"), names("/project"));
}

fn collect_one(path: &str) -> Result<AssetBundle, AssetError> {
    let mut provider = MemoryProvider::new();

    provider.insert(&format!("/project/{path}"), "a");

    let selection = AssetSelection {
        files: vec![".greybel-*".to_owned()],
        exclude: Vec::new(),
        ingame_folder: "/root/assets".to_owned(),
    };

    poll_ready_output(selection.collect(&Uri::memory("/project"), &provider))
}

#[test]
fn should_refuse_an_asset_named_like_an_asset_record_or_a_bundle_part() {
    let record = format!("{}x1", AssetBundle::RECORD_PREFIX);
    let part = format!("{}x1.1", AssetBundle::PART_PREFIX);

    assert_eq!(collect_one(&record), Err(AssetError::ReservedName(record)));
    assert_eq!(
        collect_one(&part),
        Err(AssetError::ReservedBundleName(part))
    );
}
