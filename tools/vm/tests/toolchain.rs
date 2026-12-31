use vm::request::ToolchainSelection;

#[test]
fn should_read_pnpm_from_the_package_manager() {
    let version = ToolchainSelection::parse_package_manager(
        r#"{ "name": "apps", "packageManager": "pnpm@11.5.2" }"#,
    );

    assert_eq!(version.as_deref(), Some("11.5.2"));
}

#[test]
fn should_read_a_package_version_from_a_lockfile() {
    let lock = "version = 4\n\n[[package]]\nname = \"wasm-bindgen-macro\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"wasm-bindgen\"\nversion = \"0.2.130\"\n";

    assert_eq!(
        ToolchainSelection::parse_locked_version(lock, "wasm-bindgen").as_deref(),
        Some("0.2.130")
    );
}

#[test]
fn should_read_the_cargo_tools() {
    let tools = ToolchainSelection::parse_cargo_tools(
        "[cargo]\nreman-cli = \"1.1.1\"\ntypeport-cli = \"0.3.0\"\n",
    )
    .expect("a [cargo] table");

    assert_eq!(
        tools.into_iter().collect::<Vec<_>>(),
        [
            ("reman-cli".to_owned(), "1.1.1".to_owned()),
            ("typeport-cli".to_owned(), "0.3.0".to_owned()),
        ]
    );
}
