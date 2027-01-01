use greybel_core::Position;
use greybel_type_analyzer::{Analyzer, SharedModules};

use crate::support::shared_modules::{
    PROGRAMS, STORE, create_programs, create_with, describe, is_layered, share, shared_paths,
};
use crate::support::uri;

#[test]
fn should_report_and_show_the_same_when_programs_share_the_analysis_of_their_modules() {
    let mut workspace = create_programs();
    let expected = describe(&workspace);

    share(&mut workspace);

    assert_eq!(shared_paths(&workspace), [STORE, "/tool.src"]);
    for (path, _) in &PROGRAMS[..5] {
        assert!(is_layered(&workspace, path), "{path}");
    }

    let lines = describe(&workspace);

    for (line, expected) in lines.iter().zip(&expected) {
        assert_eq!(line, expected);
    }
    assert_eq!(lines.len(), expected.len());
}

#[test]
fn should_analyze_a_program_with_a_class_alone() {
    let mut workspace = create_programs();

    share(&mut workspace);

    assert!(!is_layered(&workspace, "/class.src"));
}

#[test]
fn should_analyze_few_programs_alone() {
    let mut workspace = create_with("module.exports = {}\n", &PROGRAMS[..2]);

    share(&mut workspace);

    assert_eq!(shared_paths(&workspace), [""; 0]);
    assert!(!is_layered(&workspace, "/plain.src"));
}

#[test]
fn should_not_share_modules_that_can_change_the_globals_of_a_program() {
    for source in [
        "globals.shown = 1\nmodule.exports = {}\n",
        "class Store\nend class\nmodule.exports = Store\n",
        "#include \"./plain.src\"\nmodule.exports = {}\n",
    ] {
        let mut workspace = create_with(source, &PROGRAMS);

        share(&mut workspace);

        assert_eq!(shared_paths(&workspace), [""; 0], "{source}");
    }
}

#[test]
fn should_analyze_a_program_alone_after_a_change_of_a_shared_module() {
    let mut workspace = create_programs();

    share(&mut workspace);
    workspace.set_file(
        &uri(STORE),
        "Store = {\"New\": 1}\nmodule.exports = Store\n",
    );

    assert!(!is_layered(&workspace, "/plain.src"));

    let hover = Analyzer::new(&workspace)
        .hover(&uri(STORE), Position::new(1, 2))
        .expect("a hover over Store");

    assert!(!hover.text.contains("add"), "{}", hover.text);

    share(&mut workspace);

    assert!(is_layered(&workspace, "/plain.src"));
}

#[test]
fn should_keep_the_shared_analysis_after_a_change_of_a_program() {
    let mut workspace = create_programs();

    share(&mut workspace);
    workspace.set_file(
        &uri("/plain.src"),
        "#import Tool from \"./tool.src\"\nx = Tool.count\n",
    );

    assert!(is_layered(&workspace, "/plain.src"));
}

#[test]
fn should_keep_programs_alone_when_the_shared_analysis_is_interrupted() {
    let mut workspace = create_programs();

    assert!(!SharedModules::update(&mut workspace, || true));
    assert!(!is_layered(&workspace, "/plain.src"));
}

#[test]
fn should_free_the_shared_analysis() {
    let mut workspace = create_programs();

    share(&mut workspace);
    SharedModules::clear(&mut workspace);

    assert_eq!(shared_paths(&workspace), [""; 0]);
    assert!(!is_layered(&workspace, "/plain.src"));
}
