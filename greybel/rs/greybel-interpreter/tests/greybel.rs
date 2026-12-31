use greybel_core::{Dialect, ParserOptions};
use greybel_documents::{DocumentOptions, Uri, Workspace};
use greybel_documents_memory_provider::MemoryProvider;
use greybel_interpreter::{CompileOptions, Program};
use greybel_test_support::interpreter::test_api::{run, run_as, run_with_eager_collection};

use crate::support::create_snapshot;

#[test]
fn should_run_every_script_fixture() {
    insta::glob!("fixtures/greybel/scripts/*.src", |path| {
        let dialect = Dialect::Greybel;
        let (output, error) = run_as(path, dialect);
        let snapshot = create_snapshot(&output, error);
        insta::assert_snapshot!(snapshot);
    });
}

#[test]
fn should_print_the_same_when_collecting_after_every_instruction() {
    insta::glob!("fixtures/greybel/scripts/*.src", |path| {
        if path.ends_with("fib.src") {
            return;
        }
        let expected_output = run(path);
        let collection_output = run_with_eager_collection(path, Dialect::Greybel);
        assert_eq!(collection_output, expected_output, "{}", path.display());
    });
}

#[test]
fn should_refuse_export_outside_a_module() {
    let provider: MemoryProvider = [
        (
            "/entry.src",
            "export result = function()\n\treturn 42\nend function\nprint(result)",
        ),
        ("/including.src", "#include \"part.src\""),
        ("/part.src", "x = 1\nexport class Part\nend class"),
        (
            "/main.src",
            "#import lib from \"lib.src\"\nprint(lib.result)",
        ),
        ("/lib.src", "#include \"part.src\"\nexport result = 42"),
    ]
    .into_iter()
    .collect();
    let compile = |path: &str| {
        let mut workspace = Workspace::new(DocumentOptions {
            parser: ParserOptions::new(Dialect::Greybel),
            ..DocumentOptions::default()
        });
        let entry = Uri::memory(path);

        workspace.load(&entry, &provider).expect("loads");

        let graph = workspace.module_graph(&entry).expect("a module graph");
        let options = CompileOptions {
            dialect: Dialect::Greybel,
            ..CompileOptions::default()
        };

        Program::compile(&graph, &options)
            .map(drop)
            .map_err(|error| error.to_string())
    };
    let message = "`export` only works in a module loaded with `#import`; here it runs in the main program, which has no `module`.";

    assert_eq!(
        compile("/entry.src"),
        Err(format!("/entry.src:1:1: {message}"))
    );
    assert_eq!(
        compile("/including.src"),
        Err(format!("/part.src:2:1: {message}"))
    );
    assert_eq!(compile("/main.src"), Ok(()));
}
