use greybel_core::{Position, Range};
use greybel_documents::PathResolution;
use greybel_documents_memory_provider::MemoryProvider;
use greybel_type_analyzer::{Database, Dialect, Workspace};

use super::uri;
use super::workspace::load;

pub const LIBRARY: &str = "/app/library.src";

pub const LIBRARY_SOURCE: &str = "copy = value\nfixed = 1\npick(copy)\nprint only_tex\n";

pub fn create_two_programs() -> Workspace<Database> {
    let provider = MemoryProvider::from_iter([
        (
            "/app/number.src",
            "value = 1\nonly_number = 1\npick = function(count, extra)\nend function\n#include \"library.src\"\n",
        ),
        (
            "/app/text.src",
            "value = \"x\"\nonly_text = 1\npick = function(name)\nend function\n#include \"library.src\"\n",
        ),
        (LIBRARY, LIBRARY_SOURCE),
    ]);

    load(
        Dialect::Greybel,
        &provider,
        &["/app/number.src", "/app/text.src"],
    )
}

pub fn library_range() -> Range {
    Range::new(Position::new(1, 1), Position::new(5, 1))
}

pub const OUTER_TABLE: &str = "/outer/src/lib/table.src";

pub const OUTER_MAIN: &str = "/outer/src/main.src";

pub const NESTED_TABLE: &str = "/outer/tools/other/src/lib/table.src";

pub const NESTED_MAIN: &str = "/outer/tools/other/src/main.src";

pub fn create_nested_projects(outer_main: &str) -> Workspace<Database> {
    let mut provider = MemoryProvider::with_resolution(
        PathResolution::default().with_folders([uri("/outer"), uri("/outer/tools/other")]),
    );

    provider.insert(OUTER_TABLE, "TABLE = {\"name\": \"outer\"}\n");
    provider.insert(OUTER_MAIN, outer_main);
    provider.insert(NESTED_TABLE, "TABLE = {\"name\": \"other\"}\n");
    provider.insert(
        NESTED_MAIN,
        "import_code(\"/src/lib/table.src\")\nprint(\"other: \" + TABLE.name)\n",
    );

    load(Dialect::GreyScript, &provider, &[OUTER_MAIN, NESTED_MAIN])
}
