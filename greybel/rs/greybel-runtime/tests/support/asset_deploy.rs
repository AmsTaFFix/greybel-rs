use std::borrow::Cow;

use super::editor::{AssetSettings, Environment, Launch, RunUser};
use super::{Harness, MAIN, create_mock_launch};

pub struct AssetRun {
    pub exclude: &'static [&'static str],
    pub is_editing: bool,
    pub summary: &'static str,
    pub types: &'static str,
}

pub const ASSET_RUNS: &[AssetRun] = &[
    AssetRun {
        exclude: &[],
        is_editing: false,
        summary: "Assets: 2 written, 0 unchanged, 0 deleted.",
        types: "file file null",
    },
    AssetRun {
        exclude: &[],
        is_editing: true,
        summary: "Assets: 0 written, 2 unchanged, 0 deleted.",
        types: "file file file",
    },
    AssetRun {
        exclude: &["maps/b.txt"],
        is_editing: false,
        summary: "Assets: 1 written, 0 unchanged, 1 deleted.",
        types: "file null file",
    },
];

pub fn create_asset_harness(folder: &str) -> Harness {
    // Deploy writes as root, so the program also runs as root to edit those files.
    let program = format!(
        "computer = get_shell.host_computer\n\
         if params.len > 0 then\n\
         \tcomputer.File(\"{folder}/maps/a.txt\").set_content(\"edited\")\n\
         \tcomputer.touch(\"{folder}\", \"notes.txt\")\n\
         end if\n\
         types = []\n\
         for path in [\"maps/a.txt\", \"maps/b.txt\", \"notes.txt\"]\n\
         \ttypes.push(typeof(computer.File(\"{folder}/\" + path)))\n\
         end for\n\
         print(types.join(\" \"))"
    );

    Harness::with_shared_world(&[
        (MAIN, program.as_str()),
        ("file:///project/maps/a.txt", "a"),
        ("file:///project/maps/b.txt", "b"),
    ])
}

pub fn create_asset_launch(
    folder: &str,
    run: &AssetRun,
    environment: Environment,
) -> Launch<'static> {
    Launch {
        root: Some("file:///project".into()),
        environment,
        params: Cow::Owned(if run.is_editing {
            vec!["edit".to_owned()]
        } else {
            Vec::new()
        }),
        assets: Some(AssetSettings {
            files: vec!["maps/*.txt".to_owned()],
            exclude: run.exclude.iter().map(|path| (*path).to_owned()).collect(),
            ingame_folder: folder.to_owned(),
            bundle_module: None,
        }),
        ..create_mock_launch(false, false)
    }
}

pub fn create_root_environment() -> Environment {
    Environment::Mock {
        seed: "test".into(),
        memory_limit: 1024,
        user: Some(RunUser::Root),
    }
}

pub fn find_asset_summary(harness: &Harness) -> Option<String> {
    harness
        .logs
        .borrow()
        .iter()
        .rev()
        .find(|log| log.text.starts_with("Assets:"))
        .and_then(|log| log.text.split(" They are in ").next().map(str::to_owned))
}
