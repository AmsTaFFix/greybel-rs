use greybel_bundler::{Build, BuildError, BuildOptions, Destination};
use greybel_documents::Uri;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_test_support::future::poll_ready_output;
use greybel_transpiler::{BuildMode, UglifyOptions};

use crate::support::{
    FileMemoryProvider, MAIN, build, build_with_provider, build_with_uris,
    create_auto_compile_options, create_options, create_project, create_uri, paths,
};

#[test]
fn should_lay_out_files_relative_to_the_entry_folder() {
    let options = create_options();
    let output = build(options);

    assert_eq!(paths(&output), ["main.src", "lib/tool.src"]);
}

#[test]
fn should_point_import_code_at_the_ingame_directory() {
    let options = create_options();
    let output = build(options);

    assert!(
        output.files[0]
            .code
            .contains("import_code(\"/root/lib/tool.src\")")
    );
}

#[test]
fn should_point_import_code_at_the_resources_with_auto_compile() {
    let options = create_auto_compile_options(false);

    let output = build(options);

    let reference_import = format!(
        "import_code(\"{}/lib/tool.src\")",
        output.destination.resources
    );

    assert!(output.files[0].code.contains(&reference_import));
}

#[test]
fn should_rename_the_entry_output() {
    let options = BuildOptions {
        output_name: Some("app.src".to_owned()),
        ..create_options()
    };
    let output = build(options);

    assert_eq!(
        (paths(&output), output.entries.clone()),
        (vec!["app.src", "lib/tool.src"], vec!["app.src".to_owned()])
    );
}

#[test]
fn should_refuse_an_output_name_with_several_entries() {
    let options = BuildOptions {
        output_name: Some("app.src".to_owned()),
        ..create_options()
    };
    let result = build_with_provider(
        options,
        &create_project(),
        &[MAIN, "/project/src/lib/tool.src"],
    );

    assert!(matches!(result, Err(BuildError::OutputNameWithEntries(2))));
}

#[test]
fn should_refuse_to_build_nothing() {
    let options = create_options();
    let result = build_with_provider(options, &create_project(), &[]);

    assert!(matches!(result, Err(BuildError::NoEntries)));
}

#[test]
fn should_root_several_entries_at_their_common_folder() {
    let provider: MemoryProvider = [("/p/a/main.src", "print 1"), ("/p/b/main.src", "print 2")]
        .into_iter()
        .collect();
    let output = build_with_provider(
        create_options(),
        &provider,
        &["/p/a/main.src", "/p/b/main.src"],
    )
    .expect("builds");

    assert_eq!(
        (paths(&output), output.root.path().to_owned()),
        (vec!["a/main.src", "b/main.src"], "/p".to_owned())
    );
}

#[test]
fn should_root_at_a_folder_that_contains_imported_code_outside_the_entry_folder() {
    let provider: MemoryProvider = [
        ("/p/src/main.src", "import_code(\"../lib/tool.src\")"),
        ("/p/lib/tool.src", "print 1"),
    ]
    .into_iter()
    .collect();
    let output =
        build_with_provider(create_options(), &provider, &["/p/src/main.src"]).expect("builds");

    assert_eq!(paths(&output), ["src/main.src", "lib/tool.src"]);
}

#[test]
fn should_build_one_drive_with_either_drive_letter_case() {
    let provider = FileMemoryProvider::new(&[("C:/p/a.src", "print 1"), ("c:/p/b.src", "print 2")]);
    let entries = [Uri::file("C:/p/a.src"), Uri::file("c:/p/b.src")];
    let output = build_with_uris(create_options(), &provider, &entries).expect("builds");

    assert_eq!(
        (paths(&output), output.root.path()),
        (vec!["a.src", "b.src"], "/c:/p")
    );
    assert!(output.files.iter().all(|file| {
        !std::path::Path::new(&file.path).is_absolute()
            && file.path.as_bytes().get(1) != Some(&b':')
    }));
}

#[test]
fn should_refuse_entries_on_different_drives() {
    let provider = FileMemoryProvider::new(&[("C:/p/a.src", "print 1"), ("D:/p/b.src", "print 2")]);
    let entries = [Uri::file("C:/p/a.src"), Uri::file("D:/p/b.src")];
    let result = build_with_uris(create_options(), &provider, &entries);

    assert!(matches!(result, Err(BuildError::NoCommonFolder(_, _))));
}

#[test]
fn should_build_entries_whose_only_common_folder_is_the_root() {
    let provider: MemoryProvider = [("/a/main.src", "print 1"), ("/b/main.src", "print 2")]
        .into_iter()
        .collect();
    let output = build_with_provider(create_options(), &provider, &["/a/main.src", "/b/main.src"])
        .expect("builds");

    assert_eq!(paths(&output), ["a/main.src", "b/main.src"]);
}

#[test]
fn should_retain_api_names_and_params_when_uglifying() {
    let provider: MemoryProvider = [("/p/main.src", "count = params.len\nprint count")]
        .into_iter()
        .collect();
    let options = BuildOptions {
        transpile: greybel_transpiler::TranspileOptions {
            mode: BuildMode::Uglify(UglifyOptions::default()),
            ..create_options().transpile
        },
        ..create_options()
    };
    let output = build_with_provider(options, &provider, &["/p/main.src"]).expect("builds");
    let code = &output.files[0].code;

    assert!(
        code.contains("params") && code.contains("print") && !code.contains("count"),
        "{code}"
    );
}

#[test]
fn should_build_the_same_asynchronously() {
    let entries = [create_uri(MAIN)];
    let build = Build::new(create_options(), &mut fastrand::Rng::with_seed(7), &entries);
    let provider = create_project();
    let output =
        poll_ready_output(build.run_async(&[create_uri(MAIN)], &provider)).expect("builds");

    assert_eq!(
        output,
        build.run(&[create_uri(MAIN)], &provider).expect("builds")
    );
}

#[test]
fn should_derive_stable_resource_names_from_the_project_entries() {
    let entries = [create_uri(MAIN), create_uri("/project/src/other.src")];
    let first = Destination::new("/root/", &mut fastrand::Rng::with_seed(1), &entries);
    let second = Destination::new("/root/", &mut fastrand::Rng::with_seed(999), &entries);
    let other = Destination::new(
        "/root/",
        &mut fastrand::Rng::with_seed(1),
        &[create_uri(MAIN)],
    );

    assert_eq!(first.resources, second.resources);
    assert_ne!(first.resources, other.resources);
    assert_ne!(first.temporary_folder_name, second.temporary_folder_name);
}

#[test]
fn should_name_the_resources_folder_inside_the_ingame_directory() {
    let mut rng = fastrand::Rng::with_seed(1);
    let destination = Destination::new(" /root/ ", &mut rng, &[create_uri(MAIN)]);
    let name = destination
        .resources
        .strip_prefix("/root/")
        .expect("inside /root");

    assert_eq!(
        (
            destination.directory.as_str(),
            name.len(),
            destination.temporary_folder_name.len()
        ),
        ("/root", 5, 5)
    );
}
