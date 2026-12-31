use greybel_core::Dialect;
use greybel_documents::{ModuleGraph, ModuleId, OnceSite, ProgramGraph};

use crate::support::{create_options, create_recording_provider, create_uri};

fn load(files: &[(&str, &str)]) -> ModuleGraph {
    ModuleGraph::load(
        &create_uri("/main.src"),
        &create_options(Dialect::GreyScript),
        &create_recording_provider(files),
    )
    .expect("loads")
}

fn label(graph: &ModuleGraph, id: ModuleId) -> String {
    graph
        .module(id)
        .uri
        .slash_label()
        .trim_start_matches('/')
        .to_owned()
}

fn outline(files: &[(&str, &str)]) -> String {
    let graph = load(files);
    let plan = graph.once_plan();
    let labels = |ids: &[ModuleId]| {
        ids.iter()
            .map(|&id| label(&graph, id))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut lines = vec![format!("prelude: {}", labels(plan.prelude()))];

    for id in graph.ids() {
        let ast = &graph.module(id).ast;

        for (node, ..) in graph.code_directives(id) {
            let line = ast.lines().line(ast.span(node).start);
            let site = match plan.site(id, node) {
                Some(OnceSite::Include) => "include".to_owned(),
                Some(OnceSite::Run(run)) => format!("run {}", labels(run)),
                None => continue,
            };

            lines.push(format!("{}:{line} {site}", label(&graph, id)));
        }
    }

    for conflict in plan.conflicts() {
        lines.push(format!(
            "conflict: {}",
            graph.describe_once_conflict(conflict)
        ));
    }

    for site in plan.block_imports() {
        let ast = &graph.module(site.file).ast;

        lines.push(format!(
            "block: {}:{}",
            label(&graph, site.file),
            ast.lines().line(ast.span(site.node).start)
        ));
    }

    lines.join("\n")
}

#[test]
fn should_run_a_file_that_a_module_loads_with_import_code_at_program_start() {
    let outline = outline(&[
        ("/main.src", "#import m from \"m.src\"\nprint LIBV"),
        ("/m.src", "import_code(\"lib.src\")\nmodule.exports = 1"),
        ("/lib.src", "LIBV = 1"),
    ]);

    assert_eq!(outline, "prelude: lib.src\nm.src:1 run lib.src");
}

#[test]
fn should_run_a_file_that_two_modules_load_once_at_program_start() {
    let outline = outline(&[
        (
            "/main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"",
        ),
        ("/a.src", "import_code(\"lib.src\")"),
        (
            "/b.src",
            "#include_once \"util.src\"\nimport_code(\"lib.src\")",
        ),
        ("/lib.src", "#include_once \"util.src\""),
        ("/util.src", "UTIL = 1"),
    ]);

    assert_eq!(
        outline,
        "prelude: util.src, lib.src\na.src:1 run util.src, lib.src\nlib.src:1 run util.src\nb.src:1 run \
         util.src\nb.src:2 run util.src, lib.src"
    );
}

#[test]
fn should_run_the_files_a_file_loads_once_before_it() {
    let outline = outline(&[
        (
            "/main.src",
            "import_code(\"a.src\")\nimport_code(\"b.src\")",
        ),
        ("/a.src", "A = 1\nimport_code(\"b.src\")"),
        ("/b.src", "B = 1"),
    ]);

    assert_eq!(
        outline,
        "prelude: \nmain.src:1 run b.src, a.src\nmain.src:2 run b.src\na.src:2 run b.src"
    );
}

#[test]
fn should_list_an_import_code_in_a_function_of_the_main_program() {
    let outline = outline(&[
        (
            "/main.src",
            "f = function\n\timport_code(\"lib.src\")\nend function",
        ),
        ("/lib.src", "LIBV = 1"),
    ]);

    assert_eq!(
        outline,
        "prelude: \nmain.src:2 run lib.src\nblock: main.src:2"
    );
}

#[test]
fn should_include_a_file_loaded_with_a_single_include_once_like_include() {
    let outline = outline(&[
        (
            "/main.src",
            "f = function\n\t#include_once \"lib.src\"\nend function",
        ),
        ("/lib.src", "LIBV = 1"),
    ]);

    assert_eq!(outline, "prelude: \nmain.src:2 include");
}

#[test]
fn should_refuse_a_file_loaded_with_include_once_twice_with_one_use_in_a_function() {
    let outline = outline(&[
        (
            "/main.src",
            "#include_once \"lib.src\"\nf = function\n\t#include_once \"lib.src\"\nend function",
        ),
        ("/lib.src", "LIBV = 1"),
    ]);

    assert_eq!(
        outline,
        "prelude: \nmain.src:1 run lib.src\nmain.src:3 run lib.src\nconflict: \"/lib.src\" is loaded with \
         #include_once more than once (/main.src:1, /main.src:3), so each #include_once of it must be at the top \
         level of its file, not in a function or block: /main.src:3."
    );
}

#[test]
fn should_count_each_include_of_a_file_as_a_use_of_its_include_once() {
    let outline = outline(&[
        (
            "/main.src",
            "#include \"part.src\"\nf = function\n\t#include \"part.src\"\nend function",
        ),
        ("/part.src", "#include_once \"lib.src\""),
        ("/lib.src", "LIBV = 1"),
    ]);

    assert!(
        outline.contains(
            "more than once (/part.src:1), so each #include_once of it must be at the top level of its file, not \
             in a function or block: /part.src:1."
        ),
        "{outline}"
    );
}

#[test]
fn should_refuse_a_file_loaded_with_import_code_and_include_once() {
    let outline = outline(&[
        (
            "/main.src",
            "import_code(\"lib.src\")\n#include_once \"lib.src\"",
        ),
        ("/lib.src", "LIBV = 1"),
    ]);

    assert!(
        outline.ends_with(
            "conflict: \"/lib.src\" is loaded with both import_code and #include_once (/main.src:1, /main.src:2); \
             load it with one of them."
        ),
        "{outline}"
    );
}

#[test]
fn should_refuse_mixed_loads_in_any_order() {
    let conflicts = |files: &[(&str, &str)]| {
        let graph = load(files);

        graph
            .once_plan()
            .conflicts()
            .iter()
            .map(|conflict| graph.describe_once_conflict(conflict))
            .collect::<Vec<_>>()
    };
    let message = |sites: &str| {
        vec![format!(
            "\"/lib.src\" is loaded with both import_code and #include_once ({sites}); load it with one of them."
        )]
    };

    for _ in 0..20 {
        assert_eq!(
            conflicts(&[
                (
                    "/main.src",
                    "#include_once \"lib.src\"\nimport_code(\"lib.src\")"
                ),
                ("/lib.src", "LIBV = 1"),
            ]),
            message("/main.src:1, /main.src:2")
        );
        assert_eq!(
            conflicts(&[
                ("/main.src", "#include \"a.src\"\nimport_code(\"lib.src\")"),
                ("/a.src", "#include_once \"lib.src\""),
                ("/lib.src", "LIBV = 1"),
            ]),
            message("/a.src:1, /main.src:2")
        );
        assert_eq!(
            conflicts(&[
                ("/main.src", "import_code(\"b.src\")\n#include \"a.src\""),
                ("/b.src", "import_code(\"lib.src\")"),
                ("/a.src", "#include_once \"lib.src\""),
                ("/lib.src", "LIBV = 1"),
            ]),
            message("/b.src:1, /a.src:1")
        );
    }
}

#[test]
fn should_run_a_file_included_once_from_two_modules_inline() {
    let graph = load(&[
        (
            "/main.src",
            "#import a from \"a.src\"\n#import b from \"b.src\"",
        ),
        ("/a.src", "#include_once \"util.src\""),
        ("/b.src", "#include_once \"util.src\""),
        ("/util.src", "UTIL = 1"),
    ]);
    let plan = graph.once_plan();

    assert_eq!(
        plan.prelude()
            .iter()
            .map(|&id| label(&graph, id))
            .collect::<Vec<_>>(),
        ["util.src"]
    );
    assert!(plan.is_inline(plan.prelude()[0]));
    assert!(plan.conflicts().is_empty());
}
