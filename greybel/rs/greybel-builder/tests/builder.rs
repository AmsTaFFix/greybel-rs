use std::fmt::Write;

use duplex_transport::Error;
use greybel_bundler::AssetBundle;
use greybel_documents::Uri;

use crate::support::editor::{
    AssetSettings, AutoCompile, Build, BuildFailure, SplitSettings, Transform, TranspileMode,
};
use crate::support::pack::{STALE_PACK_MODULE, create_pack_harness, encode_png, pack_build};
use crate::support::requests::{build, settings};
use crate::support::runtime::{Exit, RunUser, run_in_mock};
use crate::support::{Harness, LIBRARY, MAIN};

#[test]
fn should_transform_code_as_a_build_would() {
    let mut harness = Harness::new(&[]);
    let code = "a=1\nif a==1 then print(\"one\")";
    let beautify = TranspileMode::Beautify {
        retain_parentheses: false,
        indentation_spaces: Some(2),
    };

    let beautified_code = harness.request(&Transform {
        code: code.into(),
        transpile: settings(beautify),
    });
    let failure_result = harness.request(&Transform {
        code: "x = 1 +".into(),
        transpile: settings(TranspileMode::Default),
    });

    assert_eq!(
        beautified_code,
        Ok("a = 1\nif a == 1 then print(\"one\")".to_owned())
    );
    assert!(
        matches!(
            failure_result,
            Err(Error::Failure(BuildFailure::Invalid { .. }))
        ),
        "{failure_result:?}"
    );
}

#[test]
fn should_transform_code_larger_than_the_default_message_limit() {
    let mut harness = Harness::new(&[]);
    let code = (0..10_000).fold(String::new(), |mut code, index| {
        writeln!(code, "x{index}=1").expect("writing to a String cannot fail");

        code
    });

    assert!(code.len() > 64 << 10);

    let transformed_code = harness.request(&Transform {
        code: code.as_str().into(),
        transpile: settings(TranspileMode::Default),
    });

    assert_eq!(transformed_code, Ok(code.trim_end().to_owned()));
}

#[test]
fn should_build_a_project_with_the_files_it_imports_and_its_installer() {
    let main = "import_code(\"/lib.src\")\nprint(double(4))";
    let library = "double = function(n)\n  return n * 2\nend function";
    let mut harness = Harness::new(&[(MAIN, main), (LIBRARY, library)]);

    let result = harness
        .request(&build(&[MAIN], Some(160_000), None))
        .expect("built");

    assert_eq!(result.root, "file:///project");

    let paths: Vec<&str> = result.files.iter().map(|file| file.path.as_str()).collect();

    assert_eq!(paths, ["main.src", "lib.src"]);
    assert!(
        result.files[0]
            .code
            .contains("import_code(\"/root/project/lib.src\")"),
        "{}",
        result.files[0].code
    );
    assert_eq!(result.installer.len(), 1);
    assert_eq!(result.split_parts, None);
}

#[test]
fn should_report_the_parts_of_a_split_build() {
    let mut harness = Harness::new(&[(MAIN, "print 1\nprint 2\nprint 3\nprint 4")]);

    let result = harness
        .request(&Build {
            split: Some(SplitSettings { max_chars: 20 }),
            ..build(&[MAIN], Some(160_000), None)
        })
        .expect("built");
    let paths: Vec<&str> = result.files.iter().map(|file| file.path.as_str()).collect();

    assert_eq!(paths, ["main.src", "main.1.src", "main.2.src"]);
    assert_eq!(result.split_parts, Some(2));
    assert_eq!(result.size_violations, Some(Vec::new()));
    assert!(result.installer.iter().any(|script| {
        script.code.contains("main.1.src") && script.code.contains("main.2.src")
    }));
}

#[test]
fn should_run_a_split_build_in_a_simulated_world() {
    let mut harness = Harness::new(&[(MAIN, "print 1\nprint 2\nprint 3\nprint 4")]);
    let result = harness
        .request(&Build {
            split: Some(SplitSettings { max_chars: 20 }),
            ..build(&[MAIN], None, None)
        })
        .expect("built");
    let files: Vec<(String, String)> = result
        .files
        .into_iter()
        .map(|file| {
            let uri = if file.path == "main.src" {
                MAIN.to_owned()
            } else {
                format!("file:///project/root/project/{}", file.path)
            };

            (uri, file.code)
        })
        .collect();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(uri, code)| (uri.as_str(), code.as_str()))
        .collect();

    let (exit, print_log) = run_in_mock(&files, None);

    assert_eq!(exit, Ok(Exit::Completion));
    assert_eq!(print_log.join("\n"), "1\n2\n3\n4");
}

#[test]
fn should_count_an_absolute_import_from_the_root_or_the_entry_folder() {
    let nested = "file:///project/src/main.src";
    let files = [
        (nested, "import_code(\"/lib.src\")"),
        ("file:///project/src/lib.src", "x = 1"),
        (LIBRARY, "x = 2"),
    ];
    let mut harness = Harness::new(&files);
    let paths = |result: Result<_, Error<BuildFailure>>| -> Vec<String> {
        let result: crate::support::editor::BuildResult = result.expect("built");

        result.files.into_iter().map(|file| file.path).collect()
    };

    let from_entry = paths(harness.request(&build(&[nested], None, None)));
    let from_root = paths(harness.request(&Build {
        root: Some("file:///project".into()),
        ..build(&[nested], None, None)
    }));

    assert_eq!(from_entry, ["main.src", "lib.src"]);
    assert_eq!(from_root, ["src/main.src", "lib.src"]);
}

#[test]
fn should_resolve_an_import_with_the_extensions_of_the_build() {
    let library = "file:///project/lib.gs";
    let files = [(MAIN, "import_code(\"/lib\")"), (library, "x = 1")];
    let mut harness = Harness::new(&files);

    let resolved_build = harness.request(&build(&[MAIN], None, None));
    let unresolved_build = harness.request(&Build {
        extensions: vec!["src".to_owned()].into(),
        ..build(&[MAIN], None, None)
    });

    let paths: Vec<String> = resolved_build
        .expect("built")
        .files
        .into_iter()
        .map(|file| file.path)
        .collect();

    assert_eq!(paths, ["main.src", "lib.gs"]);
    assert!(
        matches!(
            unresolved_build,
            Err(Error::Failure(BuildFailure::Invalid { .. }))
        ),
        "{unresolved_build:?}"
    );
}

#[test]
fn should_report_where_a_build_has_a_syntax_error() {
    let mut harness = Harness::new(&[
        (MAIN, "import_code(\"/lib.src\")"),
        (LIBRARY, "a = 1\nb = ("),
    ]);

    let result = harness.request(&build(&[MAIN], None, None));

    let Err(Error::Failure(BuildFailure::Invalid {
        location: Some(location),
        ..
    })) = result
    else {
        panic!("expected a syntax error with its place, got {result:?}");
    };

    assert_eq!((location.uri.as_str(), location.line), (LIBRARY, 2));
}

#[test]
fn should_report_a_build_that_fails() {
    let mut harness = Harness::new(&[(MAIN, "import_code(\"/missing.src\")")]);

    let result = harness.request(&build(&[MAIN], None, None));

    assert!(
        matches!(result, Err(Error::Failure(BuildFailure::Invalid { .. }))),
        "{result:?}"
    );
}

#[cfg(not(feature = "game"))]
#[test]
fn should_refuse_to_deploy_into_the_game_here() {
    let mut harness = Harness::new(&[(MAIN, "print(1)")]);

    let result = harness.request(&build(&[MAIN], None, Some(7777)));

    assert_eq!(result, Err(Error::Failure(BuildFailure::Unavailable)));
}

#[test]
fn should_refuse_to_deploy_a_file_longer_than_the_game_saves() {
    let library = format!("x = \"{}\"", "a".repeat(160_000));
    let mut harness = Harness::new(&[(MAIN, "import_code(\"/lib.src\")"), (LIBRARY, &library)]);

    let result = harness.request(&build(&[MAIN], None, Some(7777)));

    assert_eq!(
        result.map(|_| ()),
        Err(Error::Failure(BuildFailure::Invalid {
            message: "lib.src has 160,004 characters; Grey Hack saves at most 160,000 per file."
                .into(),
            location: None,
        }))
    );
}

fn create_asset_settings(files: &[&str], exclude: &[&str]) -> AssetSettings {
    AssetSettings {
        files: files.iter().map(|file| (*file).to_owned()).collect(),
        exclude: exclude.iter().map(|file| (*file).to_owned()).collect(),
        ingame_folder: "/root/project/assets".to_owned(),
        bundle_module: None,
    }
}

fn request_invalid_build(harness: &mut Harness, message: &Build<'static>) -> String {
    match harness.request(message) {
        Err(Error::Failure(BuildFailure::Invalid { message, .. })) => message.clone(),
        other => panic!("the build is invalid, not {other:?}"),
    }
}

#[test]
fn should_copy_the_matched_assets_into_the_output_and_the_installer() {
    let mut harness = Harness::new(&[
        (MAIN, "print 1"),
        ("file:///project/maps/e1m1.txt", "#..#"),
        ("file:///project/maps/draft.txt", "draft"),
    ]);
    let result = harness
        .request(&Build {
            root: Some("file:///project".into()),
            assets: Some(create_asset_settings(&["maps/*.txt"], &["maps/draft.txt"])),
            ..build(&[MAIN], Some(160_000), None)
        })
        .expect("built");
    let assets: Vec<(&str, &str)> = result
        .assets
        .iter()
        .flatten()
        .map(|file| (file.path.as_str(), file.code.as_str()))
        .collect();

    assert_eq!(assets, [("assets/maps/e1m1.txt", "#..#")]);
    assert!(result.installer.iter().any(|script| {
        script
            .code
            .contains("m(\"/root/project/assets/maps/e1m1.txt\",\"#..#\",1)")
    }));
}

#[test]
fn should_build_with_the_generated_bundle_module_and_return_it() {
    let mut harness = Harness::new(&[
        (
            MAIN,
            "#import assets from \"bundle.src\"\nprint(assets.read(\"maps/e1m1.txt\"))",
        ),
        ("file:///project/maps/e1m1.txt", "#..#"),
        ("file:///project/maps/e1m2.txt", "#.#"),
    ]);
    let result = harness
        .request(&Build {
            root: Some("file:///project".into()),
            assets: Some(AssetSettings {
                bundle_module: Some("bundle.src".into()),
                ..create_asset_settings(&["maps/*.txt"], &[])
            }),
            ..build(&[MAIN], None, None)
        })
        .expect("built");
    let assets: Vec<(&str, &str)> = result
        .assets
        .iter()
        .flatten()
        .map(|file| (file.path.as_str(), file.code.as_str()))
        .collect();
    let modules: Vec<&str> = result
        .modules
        .iter()
        .flatten()
        .map(|file| file.path.as_str())
        .collect();

    let part = AssetBundle {
        ingame_folder: String::new(),
        project_key: AssetBundle::create_project_key(
            &Uri::parse("file:///project").expect("a folder URI"),
        ),
        files: Vec::new(),
    }
    .part_name(1);

    assert_eq!(assets, [(format!("assets/{part}").as_str(), "#..##.#")]);
    assert_eq!(modules, ["bundle.src"]);
    assert!(result.files[0].code.contains("\"maps/e1m2.txt\":[0,4,3]"));
}

#[test]
fn should_not_return_a_bundle_module_that_matches_the_project_file() {
    let main = "#import assets from \"bundle.src\"\nprint(assets.read(\"maps/e1m1.txt\"))";
    let message = Build {
        root: Some("file:///project".into()),
        assets: Some(AssetSettings {
            bundle_module: Some("bundle.src".into()),
            ..create_asset_settings(&["maps/*.txt"], &[])
        }),
        ..build(&[MAIN], None, None)
    };
    let first = Harness::new(&[(MAIN, main), ("file:///project/maps/e1m1.txt", "#..#")])
        .request(&message)
        .expect("built");
    let module = &first.modules.as_deref().unwrap_or_default()[0].code;
    let second = Harness::new(&[
        (MAIN, main),
        ("file:///project/bundle.src", module),
        ("file:///project/maps/e1m1.txt", "#..#"),
    ])
    .request(&message)
    .expect("built");

    assert_eq!(second.modules.as_deref(), Some(&[][..]));
}

#[test]
fn should_match_asset_patterns_from_the_project_folder_for_entries_in_a_subfolder() {
    let entry = "file:///project/src/main.src";
    let mut harness = Harness::new(&[
        (entry, "print 1"),
        ("file:///project/assets/maps/e1m1.txt", "#..#"),
    ]);
    let result = harness
        .request(&Build {
            root: Some("file:///project".into()),
            assets: Some(create_asset_settings(&["assets/**/*.txt"], &[])),
            ..build(&[entry], None, None)
        })
        .expect("built");
    let paths: Vec<&str> = result
        .assets
        .iter()
        .flatten()
        .map(|file| file.path.as_str())
        .collect();

    assert_eq!(paths, ["assets/assets/maps/e1m1.txt"]);
}

#[test]
fn should_refuse_an_asset_pattern_without_a_match() {
    let mut harness = Harness::new(&[(MAIN, "print 1")]);
    let message = request_invalid_build(
        &mut harness,
        &Build {
            root: Some("file:///project".into()),
            assets: Some(create_asset_settings(&["maps/*.txt"], &[])),
            ..build(&[MAIN], None, None)
        },
    );

    assert_eq!(message, "The asset pattern `maps/*.txt` matches no file.");
}

#[test]
fn should_refuse_an_asset_above_the_file_limit() {
    let content = "#".repeat(160_001);
    let mut harness = Harness::new(&[(MAIN, "print 1"), ("file:///project/map.txt", &content)]);
    let message = request_invalid_build(
        &mut harness,
        &Build {
            root: Some("file:///project".into()),
            assets: Some(create_asset_settings(&["map.txt"], &[])),
            ..build(&[MAIN], None, None)
        },
    );

    assert_eq!(
        message,
        "The asset map.txt has 160001 characters; Grey Hack saves at most 160000 per file."
    );
}

#[test]
fn should_refuse_an_asset_on_the_path_of_a_build_file() {
    let mut harness = Harness::new(&[
        (MAIN, "print 1"),
        ("file:///project/assets/main.src", "data"),
    ]);
    let message = request_invalid_build(
        &mut harness,
        &Build {
            root: Some("file:///project".into()),
            ingame_directory: "/root/project/assets".into(),
            assets: Some(create_asset_settings(&["main.src"], &[])),
            ..build(&[MAIN], None, None)
        },
    );

    assert!(message.contains("would both be"), "{message}");
}

#[test]
fn should_pack_images_next_to_the_assets_and_build_with_the_new_module() {
    let mut harness = create_pack_harness(STALE_PACK_MODULE, encode_png(&[255, 0, 0, 0, 0, 255]));
    let result = harness.request(&pack_build()).expect("built");
    let assets: Vec<&str> = result
        .assets
        .iter()
        .flatten()
        .map(|file| file.path.as_str())
        .collect();
    let modules = result.modules.as_deref().unwrap_or_default();

    assert_eq!(assets, ["assets/art.pak"]);
    assert_eq!(modules.len(), 1);
    assert_eq!(modules[0].path, "art.src");
    assert!(
        modules[0]
            .code
            .contains("\t[2, 1],\n])\nexport const IMAGES = {\n\t\"art/a.png\": PACK.images[0],\n")
    );
    assert!(
        result
            .files
            .iter()
            .any(|file| file.code.contains("ImagePack.create")),
        "{:?}",
        result.files
    );
    assert!(!result.files.iter().any(|file| file.code.contains(": 7")));
}

#[test]
fn should_return_a_pack_module_only_while_it_differs_from_the_project_file() {
    let image = encode_png(&[255, 0, 0, 0, 0, 255]);
    let first = create_pack_harness(STALE_PACK_MODULE, image.clone())
        .request(&pack_build())
        .expect("built");
    let module = &first.modules.as_deref().unwrap_or_default()[0].code;
    let unchanged = create_pack_harness(module, image)
        .request(&pack_build())
        .expect("built");
    let changed = create_pack_harness(module, encode_png(&[255, 0, 0, 0, 0, 255, 255, 0, 0]))
        .request(&pack_build())
        .expect("built");
    let changed_paths: Vec<&str> = changed
        .modules
        .iter()
        .flatten()
        .map(|file| file.path.as_str())
        .collect();

    assert_eq!(unchanged.modules.as_deref(), Some(&[][..]));
    assert_eq!(changed_paths, ["art.src"]);
    assert!(
        changed.modules.as_deref().unwrap_or_default()[0]
            .code
            .contains("\t[3, 1],\n")
    );
}

#[test]
fn should_compile_every_entry_of_an_installer_in_a_simulated_world() {
    let entries = [
        "file:///project/src/main.src",
        "file:///project/src/gc_details.src",
        "file:///project/src/tools/scan.src",
    ];
    let main = "print 1\n".repeat(400);
    let files = [
        (entries[0], main.as_str()),
        (entries[1], "print 2"),
        (entries[2], "print 3"),
    ];
    // Each part runs as a program of its own, which it deletes at its end.
    let program =
        "get_shell.host_computer.touch(parent_path(program_path), program_path.split(\"/\")[-1])";
    let check = "folder = get_shell.host_computer.File(\"/root/project\")\nfor file in folder.get_folders + folder.get_files\n  print(file.name + \" \" + file.is_binary)\nend for";

    for (count, installer_length, part_count) in [(2, 160_000, 1), (3, 160_000, 1), (3, 5_000, 3)] {
        let mut harness = Harness::new(&files);
        let result = harness
            .request(&Build {
                root: Some("file:///project".into()),
                auto_compile: Some(AutoCompile {
                    allow_import: false,
                }),
                ..build(&entries[..count], Some(installer_length), None)
            })
            .expect("built");
        let mut code = String::new();

        for script in &result.installer {
            code.push_str(program);
            code.push('\n');
            code.push_str(&script.code);
            code.push('\n');
        }

        code.push_str(check);

        let (exit, print_log) = run_in_mock(&[(MAIN, &code)], Some(RunUser::Root));
        let lines: Vec<&str> = print_log.iter().flat_map(|text| text.lines()).collect();
        let end = lines
            .iter()
            .position(|line| *line == "Build done in /root/project")
            .unwrap_or_else(|| panic!("{count} entries: {lines:#?}"));
        let mut programs = lines[end + 1..].to_vec();

        programs.sort_unstable();

        assert_eq!(exit, Ok(Exit::Completion));
        assert_eq!(result.installer.len(), part_count);
        assert_eq!(
            programs,
            ["gc_details 1", "main 1", "scan 1"][..count],
            "{count} entries"
        );
    }
}
