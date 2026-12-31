use greybel_library::Library;
use vscode_uri::Uri;

#[test]
fn should_resolve_and_read_greybel_modules() {
    for name in Library::names() {
        let uri = Library::resolve(&format!("greybel:{name}")).expect("a module");

        assert_eq!(uri.to_string(), format!("greybel:{name}"));
        assert!(
            Library::read(&uri).is_some_and(
                |source| source.contains("module.exports") || source.contains("export ")
            ),
        );
    }

    assert_eq!(Library::resolve("greybel:missing"), None);
    assert_eq!(Library::resolve("lib/util.src"), None);
    assert_eq!(Library::read(&Uri::file("/util")), None);
}
