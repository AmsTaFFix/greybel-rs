use greybel_documents_memory_provider::MemoryProvider;
use greybel_transpiler::{BeautifyOptions, BuildMode, UglifyOptions};

use crate::support::shared_dependencies::{build, create_layers};

#[test]
fn should_build_layers_of_files_that_share_their_dependencies() {
    let modes = [
        BuildMode::Default,
        BuildMode::Uglify(UglifyOptions::default()),
        BuildMode::Beautify(BeautifyOptions::default()),
    ];

    let directives: [fn(&str) -> String; 3] = [
        |path| format!("#import m from \"{path}\""),
        |path| format!("#include_once \"{path}\""),
        |path| format!("import_code(\"{path}\")"),
    ];

    for load_file in directives {
        let provider = create_layers(load_file);

        for mode in &modes {
            let code = build(&provider, mode.clone());

            assert_eq!(code.matches("last layer").count(), 2, "{mode:?}\n{code}");
        }
    }
}

#[test]
fn should_hoist_a_literal_for_its_occurrences_in_the_build() {
    let importer = "#import shared from \"shared.src\"";
    let includer = "#include \"shared.src\"";

    let [imported_code, included_code] = [importer, includer].map(|source| {
        let provider: MemoryProvider = [
            (
                "/main.src",
                "#import a from \"a.src\"\n#import b from \"b.src\"\n#import c from \"c.src\"",
            ),
            ("/a.src", source),
            ("/b.src", source),
            ("/c.src", source),
            ("/shared.src", "print \"a long literal\""),
        ]
        .into_iter()
        .collect();

        build(&provider, BuildMode::Uglify(UglifyOptions::default()))
    });

    assert!(
        imported_code.contains("(\"a long literal\")"),
        "{imported_code}"
    );
    assert_eq!(
        included_code.matches("a long literal").count(),
        1,
        "{included_code}"
    );
}

#[test]
fn should_count_a_literal_for_every_directive_that_writes_its_file() {
    let provider: MemoryProvider = [
        (
            "/main.src",
            "#import shared from \"shared.src\"\n#include_once \"shared.src\"",
        ),
        (
            "/shared.src",
            "print \"a long literal\"\nprint \"a long literal\"",
        ),
    ]
    .into_iter()
    .collect();

    let code = build(&provider, BuildMode::Uglify(UglifyOptions::default()));

    assert_eq!(code.matches("a long literal").count(), 1, "{code}");
}
