use std::path::{Path, PathBuf};

use greybel_builder::StaleOutput;
use greybel_builder::protocol::BuiltFile;

use crate::support::editor::{AssetSettings, Build, BuildResult};
use crate::support::requests::build;
use crate::support::{Harness, MAIN};

const ASSET_LENGTH: usize = 100_000;

fn build_with_assets(count: usize) -> BuildResult {
    let assets: Vec<(String, String)> = (0..count)
        .map(|index| {
            (
                format!("file:///project/maps/m{index}.txt"),
                "a".repeat(ASSET_LENGTH),
            )
        })
        .collect();
    let mut files = vec![(
        MAIN,
        "#import assets from \"bundle.src\"\nprint(assets.read(\"maps/m0.txt\"))",
    )];

    files.extend(
        assets
            .iter()
            .map(|(uri, text)| (uri.as_str(), text.as_str())),
    );

    Harness::new(&files)
        .request(&Build {
            root: Some("file:///project".into()),
            assets: Some(AssetSettings {
                files: vec!["maps/*.txt".to_owned()],
                exclude: Vec::new(),
                ingame_folder: "/root/project/assets".to_owned(),
                bundle_module: Some("bundle.src".to_owned()),
            }),
            ..build(&[MAIN], Some(160_000), None)
        })
        .expect("built")
}

fn convert_files(files: &[crate::support::editor::BuiltFile]) -> Vec<BuiltFile> {
    files
        .iter()
        .map(|file| BuiltFile {
            path: file.path.clone(),
            code: file.code.clone(),
        })
        .collect()
}

fn write_files(folder: &Path, files: &[BuiltFile]) {
    for file in files {
        let path = folder.join(&file.path);

        std::fs::create_dir_all(path.parent().expect("a folder")).expect("creates the folder");
        std::fs::write(path, &file.code).expect("writes");
    }
}

fn create_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "greybel-builder-stale-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);

    std::fs::create_dir_all(&folder).expect("creates the folder");

    folder
}

fn list_names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .expect("lists the folder")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .into_string()
                .expect("a UTF-8 name")
        })
        .collect();

    names.sort();

    names
}

#[test]
fn should_remove_the_installers_and_bundle_parts_a_smaller_build_no_longer_has() {
    let folder = create_folder("shrink");
    let earlier = build_with_assets(3);
    let current = build_with_assets(1);
    let earlier_installers = convert_files(&earlier.installer);
    let current_installers = convert_files(&current.installer);
    let current_assets = convert_files(current.assets.as_deref().unwrap_or_default());

    assert!(earlier_installers.len() > current_installers.len());
    assert_eq!(earlier.assets.as_ref().map(Vec::len), Some(3));
    assert_eq!(current_assets.len(), 1);

    write_files(&folder, &earlier_installers);
    write_files(
        &folder,
        &convert_files(earlier.assets.as_deref().unwrap_or_default()),
    );
    write_files(&folder, &current_installers);
    write_files(&folder, &current_assets);

    let stale = StaleOutput::find(&folder, &current_installers, &current_assets).expect("listed");
    let description = stale.describe(Path::new("build"));
    let remove_count = stale.remove().expect("removal succeeds");
    let part = current_assets[0]
        .path
        .rsplit_once('/')
        .expect("a part in the asset folder")
        .1
        .to_owned();

    assert_eq!(remove_count, earlier_installers.len() - 1 + 2);
    assert_eq!(
        description.as_deref(),
        Some(
            format!(
                "Removed {} installer script(s) and 2 bundle part(s) of earlier builds from build.",
                earlier_installers.len() - 1
            )
            .as_str()
        )
    );
    assert_eq!(list_names(&folder), ["assets", "installer0.src"]);
    assert_eq!(list_names(&folder.join("assets")), [part]);

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_keep_files_greybel_did_not_write() {
    let folder = create_folder("foreign");
    let current = build_with_assets(1);
    let installers = convert_files(&current.installer);
    let assets = convert_files(current.assets.as_deref().unwrap_or_default());

    write_files(&folder, &installers);
    write_files(&folder, &assets);
    write_files(
        &folder,
        &[
            BuiltFile {
                path: "installer4.src".to_owned(),
                code: "print(\"my own installer\")".to_owned(),
            },
            BuiltFile {
                path: "installer05.src".to_owned(),
                code: format!("{}\"/root\"", StaleOutput::INSTALLER_MARK),
            },
            BuiltFile {
                path: "assets/.greybel-bundle-other.7".to_owned(),
                code: "another project's part".to_owned(),
            },
            BuiltFile {
                path: "assets/notes.txt".to_owned(),
                code: "notes".to_owned(),
            },
        ],
    );

    let stale = StaleOutput::find(&folder, &installers, &assets).expect("listed");

    assert_eq!(stale, StaleOutput::default());
    assert_eq!(stale.describe(&folder), None);

    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn should_remove_every_installer_of_earlier_builds_when_the_build_has_none() {
    let folder = create_folder("no-installer");
    let earlier = build_with_assets(2);

    write_files(&folder, &convert_files(&earlier.installer));

    let stale = StaleOutput::find(&folder, &[], &[]).expect("listed");

    assert_eq!(stale.installers.len(), earlier.installer.len());
    assert_eq!(stale.parts, Vec::<PathBuf>::new());

    let _ = std::fs::remove_dir_all(&folder);
}
