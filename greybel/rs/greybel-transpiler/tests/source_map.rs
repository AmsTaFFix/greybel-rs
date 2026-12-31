use greybel_core::Dialect;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_source_map::Location;
use greybel_transpiler::{TranspileOptions, Transpiler};

use crate::support::source_map::find_origin;

#[test]
fn should_map_each_built_line_to_the_file_it_came_from() {
    let mut provider = MemoryProvider::new();

    provider.insert(
        "/project/main.src",
        "#include \"inc.src\"\n#import mod from \"mod.src\"\n\nimport_code(\"lib.src\")\nprint \"main\"\nf = function\n  print \"in f\"\nend function",
    );
    provider.insert("/project/inc.src", "\n\nprint \"inc\"");
    provider.insert(
        "/project/mod.src",
        "x = 1\nmodule.exports = { \"m\": \"mod\" }",
    );
    provider.insert("/project/lib.src", "\nprint \"lib\"");

    let options = TranspileOptions {
        dialect: Dialect::GreyScript,
        ..TranspileOptions::default()
    };
    let outputs = Transpiler::new(&options)
        .transpile_project(&MemoryProvider::create_uri("/project/main.src"), &provider)
        .unwrap();
    let (main_output, lib_output) = (&outputs[0], &outputs[1]);

    assert_eq!(
        find_origin(main_output, "\"inc\""),
        Some(Location::new("memory:///project/inc.src", 3))
    );
    assert_eq!(
        find_origin(main_output, "\"m\""),
        Some(Location::new("memory:///project/mod.src", 2))
    );
    assert_eq!(
        find_origin(main_output, "import_code("),
        Some(Location::new("memory:///project/main.src", 4))
    );
    assert_eq!(
        find_origin(main_output, "\"main\""),
        Some(Location::new("memory:///project/main.src", 5))
    );
    assert_eq!(
        find_origin(main_output, "\"in f\""),
        Some(Location::new("memory:///project/main.src", 7))
    );
    assert_eq!(find_origin(main_output, "MODULES={}"), None);
    assert_eq!(
        find_origin(lib_output, "\"lib\""),
        Some(Location::new("memory:///project/lib.src", 2))
    );
}

#[test]
fn should_map_block_end_lines_to_the_end_of_their_block() {
    let mut provider = MemoryProvider::new();

    provider.insert(
        "/project/main.src",
        "f = function(x)\n  if x then\n    print \"yes\"\n  else\n    print \"no\"\n  end if\nend function\nwhile false\n  print \"loop\"\nend while",
    );

    let options = TranspileOptions {
        dialect: Dialect::GreyScript,
        ..TranspileOptions::default()
    };
    let outputs = Transpiler::new(&options)
        .transpile_project(&MemoryProvider::create_uri("/project/main.src"), &provider)
        .unwrap();
    let output = &outputs[0];
    let main = "memory:///project/main.src";

    assert_eq!(find_origin(output, "end if"), Some(Location::new(main, 6)));
    assert_eq!(
        find_origin(output, "end function"),
        Some(Location::new(main, 7))
    );
    assert_eq!(
        find_origin(output, "end while"),
        Some(Location::new(main, 10))
    );
}
