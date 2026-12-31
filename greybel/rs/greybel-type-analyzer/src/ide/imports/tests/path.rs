#[path = "support/path.rs"]
mod support;

use greybel_core::Dialect;
use greybel_documents::{ImportKind, Uri};
use support::parse_target;

use super::RelativePath;

#[test]
fn should_find_the_import_target_being_typed() {
    let include = "x = 1\n#include \"lib/a";
    let import = "#import Utils from \"";
    let native_import = "import_code(\"/lib";

    let include = parse_target(include, Dialect::Greybel);
    let import = parse_target(import, Dialect::Greybel);
    let native_import = parse_target(native_import, Dialect::GreyScript);

    assert_eq!(include, Some((ImportKind::Include, "lib/a")));
    assert_eq!(import, Some((ImportKind::Import, "")));
    assert_eq!(native_import, Some((ImportKind::NativeImport, "/lib")));
}

#[test]
fn should_find_the_import_target_of_include_once_and_directive_comment_forms() {
    let targets = [
        "#include_once \"lib/a",
        "//include_once \"lib/b",
        "//include \"lib/c",
        "//include type \"lib/d",
        "//import Utils from \"lib/e",
    ]
    .map(|source| parse_target(source, Dialect::Greybel));

    assert_eq!(
        targets,
        [
            Some((ImportKind::IncludeOnce, "lib/a")),
            Some((ImportKind::IncludeOnce, "lib/b")),
            Some((ImportKind::Include, "lib/c")),
            Some((ImportKind::TypeInclude, "lib/d")),
            Some((ImportKind::Import, "lib/e")),
        ]
    );
}

#[test]
fn should_find_no_import_target_outside_an_open_import() {
    let native_import = "import_code(\"/lib";
    let closed = "#include \"a.src\" ";
    let in_a_string = "print \"#include ";
    let include = "#include \"a";

    let native_import_in_greybel = parse_target(native_import, Dialect::Greybel);
    let closed = parse_target(closed, Dialect::Greybel);
    let in_a_string = parse_target(in_a_string, Dialect::Greybel);
    let include_in_miniscript = parse_target(include, Dialect::MiniScript);

    assert_eq!(native_import_in_greybel, None);
    assert_eq!(closed, None);
    assert_eq!(in_a_string, None);
    assert_eq!(include_in_miniscript, None);
}

#[test]
fn should_relate_paths() {
    let resolve_paths = |from: &str, to: &str| RelativePath::resolve_paths(from, to);

    let down = resolve_paths("/main.src", "/lib/a.src");
    let sibling = resolve_paths("/lib/a.src", "/lib/b.src");
    let up = resolve_paths("/app/main.src", "/lib/a.src");
    let across = resolve_paths("/a/b/c.src", "/a/d/e/f.src");

    assert_eq!(down, "lib/a.src");
    assert_eq!(sibling, "b.src");
    assert_eq!(up, "../lib/a.src");
    assert_eq!(across, "../d/e/f.src");
}

#[test]
fn should_relate_drive_letters_without_case() {
    let from = Uri::parse("file:///C:/p/a.src").expect("a URI");
    let to = Uri::parse("file:///c%3A/p/lib.src").expect("a URI");

    assert_eq!(
        RelativePath::resolve(&from, &to).as_deref(),
        Some("lib.src")
    );
}

#[test]
fn should_relate_only_uris_of_one_root() {
    let main = Uri::memory("/app/main.src");

    let memory = RelativePath::resolve(&main, &Uri::memory("/lib/a.src"));
    let file = RelativePath::resolve(&main, &Uri::file("/lib/a.src"));

    assert_eq!(memory.as_deref(), Some("../lib/a.src"));
    assert_eq!(file, None);
}
