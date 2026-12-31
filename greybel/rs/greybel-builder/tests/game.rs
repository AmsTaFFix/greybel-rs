use std::fmt::Write as _;

use crate::support::editor::{
    AssetSettings, AutoCompile, Build, DeployStage, Import, SplitSettings,
};
use crate::support::game::{run_game_test, run_in_game};
use crate::support::requests::build;
use crate::support::{Harness, LIBRARY, MAIN, ProgressReport};

#[test]
fn should_deploy_a_build_into_the_game_and_run_it_there() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/builder{}", std::process::id());
        let main = "import_code(\"/lib.src\")\nprint(double(21))";
        let library = "double = function(n)\n  return n * 2\nend function";
        let mut harness = Harness::new(&[(MAIN, main), (LIBRARY, library)]);
        let deployment = Build {
            root: Some("file:///project".into()),
            ingame_directory: folder.clone().into(),
            auto_compile: Some(AutoCompile {
                allow_import: false,
            }),
            ..build(&[MAIN], None, Some(port))
        };

        let build_result = harness.request_on_io(&deployment).await;
        let check = format!(
            "computer = get_shell.host_computer\nprint(typeof(computer.File(\"{folder}/main\")))\nprint(typeof(computer.File(\"{folder}/main.src\")))"
        );
        let (complete, print_log) = run_in_game(port, &check).await;

        assert!(build_result.is_ok(), "{build_result:?}");
        assert!(complete);
        assert_eq!(print_log.join("\n"), "file\nnull");
    });
}

#[test]
fn should_compile_over_the_program_of_the_previous_build() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/recompile{}", std::process::id());
        let mut results = Vec::new();

        for value in ["1", "2"] {
            let main = format!("import_code(\"/lib.src\")\nprint(double({value}))");
            let library = "double = function(n)\n  return n * 2\nend function";
            let mut harness = Harness::new(&[(MAIN, main.as_str()), (LIBRARY, library)]);
            let deployment = Build {
                root: Some("file:///project".into()),
                ingame_directory: folder.clone().into(),
                auto_compile: Some(AutoCompile {
                    allow_import: false,
                }),
                ..build(&[MAIN], None, Some(port))
            };

            results.push(
                harness
                    .request_on_io(&deployment)
                    .await
                    .map(|result| result.deploy),
            );
        }

        let check = format!(
            "get_shell.launch(\"{folder}/main\")\nprint(typeof(get_shell.host_computer.File(\"{folder}/main.src\")))"
        );
        let (complete, print_log) = run_in_game(port, &check).await;

        assert!(results.iter().all(Result::is_ok), "{results:?}");
        assert!(complete);
        assert_eq!(print_log.join("\n"), "4\nnull");
    });
}

#[test]
fn should_deploy_assets_that_auto_compile_retains() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/assets{}", std::process::id());
        let mut harness =
            Harness::new(&[(MAIN, "print 1"), ("file:///project/maps/e1m1.txt", "#..#")]);
        let deployment = Build {
            root: Some("file:///project".into()),
            ingame_directory: folder.clone().into(),
            auto_compile: Some(AutoCompile {
                allow_import: false,
            }),
            assets: Some(AssetSettings {
                files: vec!["maps/*.txt".to_owned()],
                exclude: Vec::new(),
                ingame_folder: format!("{folder}/assets"),
                bundle_module: None,
            }),
            ..build(&[MAIN], None, Some(port))
        };

        let build_result = harness.request_on_io(&deployment).await;
        let check = format!(
            "print(get_shell.host_computer.File(\"{folder}/assets/maps/e1m1.txt\").get_content)"
        );
        let (complete, print_log) = run_in_game(port, &check).await;

        assert!(build_result.is_ok(), "{build_result:?}");
        assert!(complete);
        assert_eq!(print_log.join("\n"), "#..#");
    });
}

#[test]
fn should_read_bundled_assets_through_the_generated_module_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/bundle{}", std::process::id());
        let main = "#import assets from \"bundle.src\"\nprint(assets.read(\"maps/b.txt\") + assets.read(\"maps/a.txt\"))";
        let mut harness = Harness::new(&[
            (MAIN, main),
            ("file:///project/maps/a.txt", "#..#"),
            ("file:///project/maps/b.txt", "\u{4000}|"),
        ]);
        let mut deployment = Build {
            root: Some("file:///project".into()),
            ingame_directory: folder.clone().into(),
            auto_compile: Some(AutoCompile {
                allow_import: false,
            }),
            assets: Some(AssetSettings {
                files: vec!["maps/*.txt".to_owned()],
                exclude: Vec::new(),
                ingame_folder: format!("{folder}/assets"),
                bundle_module: Some("bundle.src".into()),
            }),
            ..build(&[MAIN], None, Some(port))
        };

        deployment
            .transpile
            .variables
            .insert("ASSET_FOLDER".into(), format!("{folder}/assets/"));

        let build_result = harness.request_on_io(&deployment).await;
        let check = format!(
            "get_shell.launch(\"{folder}/main\")\nprint(typeof(get_shell.host_computer.File(\"{folder}/assets/maps/a.txt\")))"
        );
        let (complete, print_log) = run_in_game(port, &check).await;
        let deploy = build_result.as_ref().ok().and_then(|result| result.deploy);

        assert!(build_result.is_ok(), "{build_result:?}");
        assert_eq!(deploy.map(|report| report.write_count), Some(2));
        assert!(complete);
        assert_eq!(print_log.join("\n"), "\u{4000}|#..#\nnull");
    });
}

#[test]
fn should_run_a_split_build_and_locate_an_error_inside_a_part() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/split{}", std::process::id());
        let mut main = String::new();

        for index in 0..4_100 {
            let _ = writeln!(main, "value{index} = \"{}\"", "a".repeat(90));
        }

        main.push_str("print \"split-done\"\nprint [1][8]");

        let mut harness = Harness::new(&[(MAIN, &main)]);
        let deployment = Build {
            root: Some("file:///project".into()),
            ingame_directory: folder.clone().into(),
            auto_compile: Some(AutoCompile {
                allow_import: false,
            }),
            split: Some(SplitSettings { max_chars: 160_000 }),
            ..build(&[MAIN], None, Some(port))
        };

        let build_result = harness.request_on_io(&deployment).await;
        let check = format!("result = get_shell.launch(\"{folder}/main\")\nprint result");
        let (complete, print_log) = run_in_game(port, &check).await;
        let output = print_log.join("\n");

        assert!(build_result.is_ok(), "{build_result:?}");
        assert_eq!(
            build_result.ok().and_then(|result| result.split_parts),
            Some(3)
        );
        assert!(complete);
        assert!(output.contains("split-done"), "{output}");
        assert!(output.contains("main.3.src"), "{output}");
    });
}

#[test]
fn should_run_a_split_build_cut_inside_functions_loops_and_literals() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/splitsyntax{}", std::process::id());
        let mut main = String::from("total = function(values)\n  sum = 0\n");

        for index in 0..120 {
            let _ = writeln!(main, "  padding{index} = \"{index}\"");
        }

        main.push_str(
            "  for value in values\n    if value % 2 == 0 then\n      sum = sum + value\n    else if value % 3 == 0 then\n      sum = sum - 1\n    else\n",
        );

        for index in 0..60 {
            let _ = writeln!(main, "      sum = sum + 0 * {index}");
        }

        main.push_str(
            "      sum = sum + 1\n    end if\n  end for\n  return sum\nend function\nvalues = [\n",
        );

        for index in 1..=150 {
            let _ = writeln!(main, "  {index},");
        }

        main.push_str("]\nprint \"split-total=\" + total(values)");

        let target_total: i64 = (1..=150)
            .map(|value| match value {
                value if value % 2 == 0 => value,
                value if value % 3 == 0 => -1,
                _ => 1,
            })
            .sum();
        let mut harness = Harness::new(&[(MAIN, &main)]);
        let deployment = Build {
            root: Some("file:///project".into()),
            ingame_directory: folder.clone().into(),
            auto_compile: Some(AutoCompile {
                allow_import: false,
            }),
            split: Some(SplitSettings { max_chars: 1_000 }),
            ..build(&[MAIN], None, Some(port))
        };

        let build_result = harness.request_on_io(&deployment).await;
        let check = format!("result = get_shell.launch(\"{folder}/main\")\nprint result");
        let (complete, print_log) = run_in_game(port, &check).await;
        let output = print_log.join("\n");

        assert!(build_result.is_ok(), "{build_result:?}");
        assert!(
            build_result
                .ok()
                .and_then(|result| result.split_parts)
                .is_some_and(|parts| parts > 3)
        );
        assert!(complete);
        assert!(
            output.contains(&format!("split-total={target_total}")),
            "{output}"
        );
    });
}

#[test]
fn should_compile_every_entry_of_an_installer_in_the_game() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/installer{}", std::process::id());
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
        let program = "get_shell.host_computer.touch(parent_path(program_path), program_path.split(\"/\")[-1])";
        let check = format!(
            "folder = get_shell.host_computer.File(\"{folder}\")\nfor file in folder.get_folders + folder.get_files\n  print(file.name + \" \" + file.is_binary)\nend for"
        );

        for (count, installer_length, part_count) in [(2, 160_000, 1), (3, 5_000, 3)] {
            let mut harness = Harness::new(&files);
            let build_result = harness
                .request_on_io(&Build {
                    root: Some("file:///project".into()),
                    ingame_directory: folder.clone().into(),
                    auto_compile: Some(AutoCompile {
                        allow_import: false,
                    }),
                    ..build(&entries[..count], Some(installer_length), None)
                })
                .await
                .expect("built");
            let mut code = String::new();

            for script in &build_result.installer {
                code.push_str(program);
                code.push('\n');
                code.push_str(&script.code);
                code.push('\n');
            }

            code.push_str(&check);

            let _ = write!(code, "\nget_shell.host_computer.File(\"{folder}\").delete");

            let (complete, print_log) = run_in_game(port, &code).await;
            let lines: Vec<&str> = print_log.iter().flat_map(|text| text.lines()).collect();
            let end = lines
                .iter()
                .position(|line| *line == format!("Build done in {folder}"))
                .unwrap_or_else(|| panic!("{count} entries: {lines:#?}"));
            let mut programs = lines[end + 1..].to_vec();

            programs.sort_unstable();

            assert!(complete, "{lines:#?}");
            assert_eq!(build_result.installer.len(), part_count);
            assert_eq!(
                programs,
                ["gc_details 1", "main 1", "scan 1"][..count],
                "{count} entries"
            );
        }
    });
}

#[test]
fn should_import_files_into_the_game_as_they_are() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/import{}", std::process::id());
        let mut harness = Harness::new(&[(MAIN, "print(1)"), (LIBRARY, "x = 2")]);
        let import = Import {
            root: "file:///project".into(),
            files: vec![MAIN.to_owned(), LIBRARY.to_owned()].into(),
            ingame_directory: folder.clone().into(),
            port,
        };

        let import_result = harness.request_on_io(&import).await;
        let check =
            format!("print(get_shell.host_computer.File(\"{folder}/lib.src\").get_content)");
        let (complete, print_log) = run_in_game(port, &check).await;

        assert_eq!(import_result, Ok(2));
        assert!(complete);
        assert_eq!(print_log, ["x = 2"]);
    });
}

#[test]
fn should_report_each_file_of_an_import_in_order_as_the_deploy_script_writes_it() {
    run_game_test(env!("CARGO_TARGET_TMPDIR"), |port| async move {
        let folder = format!("/root/progress{}", std::process::id());
        let names: Vec<String> = (1..=12)
            .map(|index| format!("file:///project/lib/f{index}.src"))
            .collect();
        let contents: Vec<String> = (1..=12).map(|index| format!("x = {index}")).collect();
        let files: Vec<(&str, &str)> = names
            .iter()
            .map(String::as_str)
            .zip(contents.iter().map(String::as_str))
            .collect();
        let mut harness = Harness::new(&files);
        let import = Import {
            root: "file:///project".into(),
            files: names.clone().into(),
            ingame_directory: folder.clone().into(),
            port,
        };

        let import_result = harness.request_on_io(&import).await;
        let check = format!(
            "for index in range(1, 12)\n  print(get_shell.host_computer.File(\"{folder}/lib/f\" + index + \".src\").get_content)\nend for"
        );
        let (complete, print_log) = run_in_game(port, &check).await;
        let progress = harness.progress.borrow().clone();
        let target_progress: Vec<ProgressReport> = std::iter::once(ProgressReport {
            stage: DeployStage::Allocation,
            count: 0,
            total: 0,
            path: None,
        })
        .chain((1..=12).map(|index| ProgressReport {
            stage: DeployStage::Write,
            count: index,
            total: 12,
            path: Some(format!("{folder}/lib/f{index}.src")),
        }))
        .chain(std::iter::once(ProgressReport {
            stage: DeployStage::Completion,
            count: 0,
            total: 0,
            path: None,
        }))
        .collect();

        assert_eq!(import_result, Ok(12));
        assert!(complete);
        assert_eq!(print_log.join("\n"), contents.join("\n"));
        assert_eq!(progress, target_progress);
    });
}
