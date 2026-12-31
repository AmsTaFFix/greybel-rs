use std::collections::BTreeSet;

use greyhack_world_storage::sql::fetch_column;
use support::build_schema;

use crate::Database;

#[path = "support/mod.rs"]
mod support;

#[tokio::test]
async fn should_create_exactly_the_registered_tables() {
    let schema = build_schema();
    let database = Database::open_in_memory_with(&schema).await.unwrap();

    let created_tables = fetch_column::<String>(
        &database.connection(),
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' \
         AND name NOT LIKE '__turso_internal%'",
        (),
    )
    .await
    .unwrap();

    let registered_tables = schema.tables();

    assert_eq!(
        created_tables.into_iter().collect::<BTreeSet<_>>(),
        registered_tables
            .iter()
            .map(|&table| table.to_owned())
            .collect()
    );
    assert_eq!(
        registered_tables.len(),
        registered_tables.iter().collect::<BTreeSet<_>>().len()
    );
}

#[test]
fn should_register_the_accounts_before_the_computers_that_reference_them() {
    let tables = build_schema().tables();
    let find_position = |table: &str| tables.iter().position(|&name| name == table).unwrap();

    let persons = find_position("persons");
    let computers = find_position("computers");
    let nodes = find_position("nodes");

    assert_eq!(find_position("schema_versions"), 0);
    assert_eq!(find_position("passwords"), 1);
    assert!(persons < computers);
    assert!(computers < find_position("computer_users"));
    assert!(computers < nodes);
    assert!(find_position("libraries") < find_position("node_libraries"));
}

#[test]
fn should_clear_no_rows_when_a_database_opens() {
    let schema = build_schema();

    let volatile = schema.volatile_sql();

    assert!(volatile.is_empty());
}
