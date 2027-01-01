use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use greybel_core::Position;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{
    Analyzer, Database, DiagnosticCache, DiagnosticKind, Dialect, Location, RootKind,
    SharedModules, TypeHierarchyItem, Workspace,
};
use salsa::EventKind;

use crate::support::shared_modules::{
    PROGRAMS, STORE, create_programs, create_with, describe, is_layered, share, shared_paths,
};
use crate::support::uri;
use crate::support::workspace::load;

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

/// `/other.src`, which `/plain.src` doesn't run, can define the member that `Shop.price` reads.
fn create_shop() -> Workspace<Database> {
    let provider = MemoryProvider::from_iter([
        (
            "/shop.src",
            "Shop = {\"name\": \"\"}\nShop.price = function()\n  return Shop.cost\nend function\nmodule.exports = Shop\n",
        ),
        ("/other.src", OTHER),
        (
            "/plain.src",
            "#import Shop from \"./shop.src\"\nprint Shop.price\n",
        ),
        (
            "/first.src",
            "#import Other from \"./other.src\"\nprint Other\n",
        ),
        (
            "/second.src",
            "#import Other from \"./other.src\"\nprint Other\n",
        ),
    ]);

    load(
        Dialect::Greybel,
        &provider,
        &["/plain.src", "/first.src", "/second.src"],
    )
}

const OTHER: &str = "#import Shop from \"./shop.src\"\nmodule.exports = Shop\n";

const OTHER_WITH_COST: &str =
    "#import Shop from \"./shop.src\"\nShop.cost = 1\nmodule.exports = Shop\n";

/// Whether what `/plain.src` reports on `path` is up to date.
fn is_current(cache: &DiagnosticCache, workspace: &Workspace<Database>, path: &str) -> bool {
    cache.is_current(
        Analyzer::new(workspace),
        &uri(path),
        &uri("/plain.src"),
        RootKind::Program,
    )
}

/// What `/plain.src` reports on `/shop.src`, after an update.
fn check_shop(cache: &mut DiagnosticCache, workspace: &Workspace<Database>) -> Vec<String> {
    let analyzer = Analyzer::new(workspace);
    let root = uri("/plain.src");

    cache.update(
        analyzer,
        &[(root.clone(), RootKind::Program)],
        1,
        false,
        || false,
    );

    analyzer
        .all_root_diagnostics_from_cache(cache, &uri("/shop.src"), &[root], &[])
        .into_iter()
        .filter(|diagnostic| diagnostic.kind == DiagnosticKind::UnknownMember)
        .map(|diagnostic| diagnostic.message)
        .collect()
}

#[test]
fn should_check_a_program_again_after_a_change_of_a_shared_module_outside_it() {
    let mut workspace = create_shop();
    let mut cache = DiagnosticCache::default();

    share(&mut workspace);

    assert_eq!(check_shop(&mut cache, &workspace).len(), 1);
    assert!(is_current(&cache, &workspace, "/shop.src"));

    workspace.set_file(&uri("/other.src"), OTHER_WITH_COST);
    assert!(!is_current(&cache, &workspace, "/shop.src"));

    share(&mut workspace);
    assert!(!is_current(&cache, &workspace, "/shop.src"));
    assert_eq!(check_shop(&mut cache, &workspace), [""; 0]);
    assert!(is_current(&cache, &workspace, "/shop.src"));
}

#[test]
fn should_keep_the_diagnostics_on_a_module_when_a_change_outside_the_program_leaves_them() {
    let mut workspace = create_shop();
    let mut cache = DiagnosticCache::default();

    share(&mut workspace);

    assert_eq!(check_shop(&mut cache, &workspace).len(), 1);

    workspace.set_file(&uri("/other.src"), format!("{OTHER}\n"));
    share(&mut workspace);

    assert!(is_current(&cache, &workspace, "/shop.src"));
    // Its own code can read a type of the module.
    assert!(!is_current(&cache, &workspace, "/plain.src"));
}

#[test]
fn should_keep_the_diagnostics_of_a_program_analyzed_alone_after_a_change_outside_it() {
    let mut workspace = create_shop();
    let mut cache = DiagnosticCache::default();

    assert_eq!(check_shop(&mut cache, &workspace).len(), 1);

    workspace.set_file(&uri("/other.src"), OTHER_WITH_COST);
    share(&mut workspace);

    assert!(is_current(&cache, &workspace, "/shop.src"));
}

const SQUARE_USER: &str = "#import Square from \"./square.src\"\nprint Square.area(Square)\n";

#[test]
fn should_search_programs_analyzed_alone_while_modules_are_shared() {
    let count = Arc::new(AtomicUsize::new(0));
    let log = count.clone();
    let database = Database::with_events(move |event| {
        if let EventKind::WillExecute { database_key } = event.kind
            && format!("{database_key:?}").starts_with("layered_analysis(")
        {
            log.fetch_add(1, Ordering::SeqCst);
        }
    });
    let provider = MemoryProvider::from_iter([
        (
            "/shape.src",
            "// @type Shape
// @property {number} size
Shape = {\"size\": 1}
Shape.area = function()
  return 1
end function
Shape.label = function()
  return 2
end function
module.exports = Shape
",
        ),
        (
            "/square.src",
            "#import Shape from \"./shape.src\"
// @type Square
// @extends Shape
Square = new Shape
// @param {Shape} other
Square.area = function(other)
  return other.area
end function
module.exports = Square
",
        ),
        ("/other.src", "Other = {}\nmodule.exports = Other\n"),
        ("/a.src", SQUARE_USER),
        ("/b.src", SQUARE_USER),
        ("/c.src", SQUARE_USER),
    ]);
    let mut workspace =
        Workspace::with_database(database, Analyzer::document_options(Dialect::Greybel));

    for path in ["/a.src", "/b.src", "/c.src", "/other.src"] {
        workspace.load(&uri(path), &provider).expect("loads");
    }

    share(&mut workspace);

    let analyzer = Analyzer::new(&workspace);
    let shape = uri("/shape.src");
    let square = uri("/square.src");
    let (name, method) = (Position::new(1, 11), Position::new(4, 8));
    let paths = |locations: Vec<Location>| -> Vec<String> {
        locations
            .into_iter()
            .map(|location| location.uri.path().to_owned())
            .collect()
    };
    let names = |items: Vec<TypeHierarchyItem>| -> Vec<String> {
        items.into_iter().map(|item| item.name).collect()
    };

    assert_eq!(
        paths(analyzer.implementations(&shape, name)),
        ["/square.src"]
    );
    assert_eq!(
        paths(analyzer.implementations(&shape, method)),
        ["/square.src"]
    );
    assert_eq!(
        names(analyzer.prepare_type_hierarchy(&shape, name)),
        ["Shape"]
    );
    assert_eq!(names(analyzer.subtypes(&shape, name)), ["Square"]);
    assert_eq!(
        names(analyzer.supertypes(&square, Position::new(2, 11))),
        ["Shape"]
    );
    // The name of a type in a comment.
    assert_eq!(
        paths(analyzer.definition(&square, Position::new(5, 12))),
        ["/shape.src"]
    );
    assert!(!analyzer.references(&shape, method).is_empty());
    assert!(analyzer.rename(&shape, method, "surface").is_some());
    assert!(!analyzer.incoming_calls(&shape, method).is_empty());
    analyzer
        .move_member(&shape, Position::new(7, 8), &uri("/other.src"))
        .expect("an edit");
    assert_eq!(count.load(Ordering::SeqCst), 0);

    // The module has an analysis without a program.
    assert!(analyzer.hover(&shape, method).is_some());
    assert_eq!(count.load(Ordering::SeqCst), 0);

    assert!(
        analyzer
            .hover(&uri("/a.src"), Position::new(2, 7))
            .is_some()
    );
    assert_ne!(count.load(Ordering::SeqCst), 0);
}
