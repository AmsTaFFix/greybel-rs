use greybel_lsp::ImportSearch;
use serde_json::json;

use crate::support::{Client, create_uri};

#[test]
fn should_list_the_files_a_document_imports_directly_and_through_others() {
    let mut client = Client::start(&[
        (
            "main.src",
            "import_code(\"lib/a.src\")\n#include \"missing.src\"\n#import util from \"lib/util.src\"",
        ),
        (
            "lib/a.src",
            "#include \"b.src\"\nimport_code(\"/main.src\")",
        ),
        ("lib/b.src", "x = 1"),
        ("lib/util.src", "module.exports = {}"),
        ("other.src", "print 1"),
    ]);

    let files = client.request::<ImportSearch>(json!({ "uri": create_uri("main.src") }));

    assert_eq!(
        files,
        [
            create_uri("lib/a.src"),
            create_uri("lib/util.src"),
            create_uri("lib/b.src")
        ]
    );
}

#[test]
fn should_list_nothing_for_a_document_without_imports() {
    let mut client = Client::start(&[("main.src", "print 1")]);

    let files = client.request::<ImportSearch>(json!({ "uri": create_uri("main.src") }));

    assert!(files.is_empty(), "{files:?}");
}
