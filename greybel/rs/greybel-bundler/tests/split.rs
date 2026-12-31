use greybel_bundler::{BuildError, BuildOptions, BuildOutput, SplitOptions};
use greybel_documents_memory_provider::MemoryProvider;
use greyhack_behaviour::{Import, inline_imports, parse_import_paths};

use crate::support::{MAIN, build_with_provider, create_options, create_project};

#[test]
fn should_cut_at_line_breaks_in_order_and_reinline_exactly() {
    let provider: MemoryProvider = [(MAIN, "print 1\nprint 2\nprint 3\nprint 4\n")]
        .into_iter()
        .collect();
    let original = build_with_provider(create_options(), &provider, &[MAIN]).expect("builds");
    let output = build_with_provider(split_options(15), &provider, &[MAIN]).expect("splits");

    assert_eq!(
        output
            .files
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
        [
            "main.src",
            "main.1.src",
            "main.2.src",
            "main.3.src",
            "main.4.src"
        ]
    );
    assert_eq!(output.split_parts, 4);
    assert_eq!(output.file("main.1.src").expect("part 1").code, "print(1)");
    assert_eq!(output.file("main.2.src").expect("part 2").code, "print(2)");
    assert_eq!(output.file("main.3.src").expect("part 3").code, "print(3)");
    assert_eq!(output.file("main.4.src").expect("part 4").code, "print(4)");
    assert!(
        output
            .files
            .iter()
            .filter(|file| file.path != "main.src")
            .all(|file| file.code.encode_utf16().count() <= 15)
    );
    assert_eq!(expand(&output, "main.src"), expand(&original, "main.src"));
}

#[test]
fn should_preserve_user_imports_and_split_oversized_direct_imports() {
    let provider: MemoryProvider = [
        (
            MAIN,
            "print 1\nimport_code(\"small.src\")\nimport_code(\"large.src\")\nprint 4",
        ),
        ("/project/src/small.src", "print 2"),
        (
            "/project/src/large.src",
            "print 30\nprint 31\nprint 32\nprint 33\nprint 34",
        ),
    ]
    .into_iter()
    .collect();
    let original = build_with_provider(create_options(), &provider, &[MAIN]).expect("builds");
    let output = build_with_provider(split_options(40), &provider, &[MAIN]).expect("splits");
    let entry = &output.file("main.src").expect("entry").code;

    assert!(
        entry.contains("import_code(\"/root/small.src\")"),
        "{entry}"
    );
    assert!(
        !entry.contains("import_code(\"/root/large.src\")"),
        "{entry}"
    );

    let first = entry
        .find("import_code(\"/root/large.1.src\")")
        .expect("part 1");
    let second = entry
        .find("import_code(\"/root/large.2.src\")")
        .expect("part 2");

    assert!(first < second, "{entry}");
    assert!(output.file("large.src").is_none());
    assert_eq!(output.split_parts, 4);
    assert_eq!(expand(&output, "main.src"), expand(&original, "main.src"));
}

#[test]
fn should_rebase_each_part_line_map_to_its_original_sources() {
    let output = build_with_provider(split_options(17), &create_project_with_lines(), &[MAIN])
        .expect("splits");
    let entry = output.file("main.src").expect("entry");
    let first = output.file("main.1.src").expect("part 1");
    let second = output.file("main.2.src").expect("part 2");

    assert!(entry.source_map.locate(1).is_none());
    assert_eq!(
        first.source_map.locate(1).map(|location| location.line),
        Some(1)
    );
    assert_eq!(
        first.source_map.locate(2).map(|location| location.line),
        Some(2)
    );
    assert_eq!(
        second.source_map.locate(1).map(|location| location.line),
        Some(3)
    );
    assert_eq!(
        second.source_map.locate(2).map(|location| location.line),
        Some(4)
    );
    assert!(second.source_map.locate(3).is_none());
}

#[test]
fn should_refuse_a_line_longer_than_max_chars() {
    let provider: MemoryProvider = [(MAIN, "print \"0123456789\"\nprint 2")]
        .into_iter()
        .collect();
    let result = build_with_provider(split_options(10), &provider, &[MAIN]);

    assert!(matches!(
        result,
        Err(BuildError::SplitLineLengthLimit { line: 1, .. })
    ));
}

#[test]
fn should_refuse_more_than_four_million_expanded_characters() {
    let library = format!("value = \"{}\"", "a".repeat(4_000_000));
    let provider: MemoryProvider = [
        (MAIN, "import_code(\"lib.src\")"),
        ("/project/src/lib.src", library.as_str()),
    ]
    .into_iter()
    .collect();
    let result = build_with_provider(split_options(160_000), &provider, &[MAIN]);

    assert!(matches!(
        result,
        Err(BuildError::SplitProgramLengthLimit { ref path, .. }) if path == "main.src"
    ));
}

#[test]
fn should_refuse_an_oversized_import_below_the_entry() {
    let provider: MemoryProvider = [
        (MAIN, "import_code(\"/first.src\")"),
        ("/first.src", "import_code(\"/second.src\")"),
        ("/second.src", "print 1\nprint 2\nprint 3"),
    ]
    .into_iter()
    .collect();
    let options = BuildOptions {
        transpile: greybel_transpiler::TranspileOptions {
            dev_mode: true,
            ..create_options().transpile
        },
        ingame_directory: "/".to_owned(),
        ..split_options(15)
    };

    let result = build_with_provider(options, &provider, &[MAIN]);

    assert!(
        matches!(
            result,
            Err(BuildError::SplitImportDepth {
                ref path,
                ref dependency,
            }) if path == "first.src" && dependency == "second.src"
        ),
        "{result:?}"
    );
}

#[test]
fn should_refuse_a_part_path_that_collides_with_an_output_file() {
    let other = "/project/src/main.1.src";
    let provider: MemoryProvider = [(MAIN, "print 1\nprint 2\nprint 3"), (other, "print 4")]
        .into_iter()
        .collect();

    let result = build_with_provider(split_options(15), &provider, &[MAIN, other]);

    assert!(matches!(
        result,
        Err(BuildError::SplitPartCollision { ref file, ref path })
            if file == "main.src" && path == "main.1.src"
    ));
}

#[test]
fn should_not_split_by_default() {
    let output = build_with_provider(create_options(), &create_project(), &[MAIN]).expect("builds");

    assert_eq!(output.split_parts, 0);
    assert!(output.file("main.1.src").is_none());
}

fn split_options(max_chars: usize) -> BuildOptions {
    BuildOptions {
        split: Some(SplitOptions { max_chars }),
        ..create_options()
    }
}

fn create_project_with_lines() -> MemoryProvider {
    [(MAIN, "print 1\nprint 2\nprint 3\nprint 4")]
        .into_iter()
        .collect()
}

fn expand(output: &BuildOutput, path: &str) -> String {
    let entry = output.file(path).expect("entry");
    let imports = parse_import_paths(&entry.code)
        .expect("imports parse")
        .into_iter()
        .map(|path| {
            let file = output
                .files
                .iter()
                .find(|file| {
                    format!(
                        "{}/{}",
                        output.upload_directory().trim_end_matches('/'),
                        file.path
                    ) == path
                })
                .unwrap_or_else(|| panic!("{path} exists"));

            Import {
                path,
                code: file.code.clone(),
                source_map: file.source_map.clone(),
            }
        })
        .collect::<Vec<_>>();

    inline_imports(
        entry.code.clone(),
        entry.source_map.clone(),
        &imports,
        Some(BuildOutput::GAME_IMPORT_LIMIT),
    )
    .expect("imports expand")
    .0
}
