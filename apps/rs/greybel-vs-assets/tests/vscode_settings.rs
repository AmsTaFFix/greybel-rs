use greybel_test_support::definition::protocols::load_major;
use typedef_schema::{Literal, Value};

use crate::support::package_json::PackageJson;
use crate::support::vscode_settings::VsCodeSettingTable;
use crate::support::{assert_up_to_date, resolve_greybel_vs_folder};

#[test]
fn should_declare_the_settings_the_schemas_name_as_the_schemas_do() {
    let path = resolve_greybel_vs_folder().join("package.json");
    let mut package =
        PackageJson::parse(&std::fs::read_to_string(&path).expect("package.json is read"));

    for table in VsCodeSettingTable::load_all() {
        package.apply(&table);
    }

    assert_up_to_date(&path, &package.to_text());
}

#[test]
fn should_default_the_ports_and_the_idle_timeout_to_the_protocol_constants() {
    let settings = VsCodeSettingTable::load("greybel-vs", "ExtensionSettings");
    let constant = |protocol: &str, major: u16, name: &str| {
        let version = load_major(protocol, major);
        let constant = version
            .latest()
            .definition
            .schema()
            .find_constant(name)
            .unwrap_or_else(|| panic!("protocols/{protocol} declares {name}"))
            .clone();

        match constant.value {
            Literal::Number(digits) => Value::Integer(digits.parse().expect("an integer")),
            literal => panic!("{name} is {literal:?}"),
        }
    };
    let hook_port = constant("greyhack", 2, "DEFAULT_PORT");

    assert_eq!(settings.find_default(&["interpreter", "port"]), hook_port);
    assert_eq!(settings.find_default(&["createIngame", "port"]), hook_port);
    assert_eq!(
        settings.find_default(&["daemon", "port"]),
        constant("daemon", 1, "DEFAULT_PORT")
    );
    assert_eq!(
        settings.find_default(&["world", "idleTimeout"]),
        constant("world", 1, "DEFAULT_IDLE_TIMEOUT_SECONDS")
    );
}
