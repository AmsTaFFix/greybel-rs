use std::collections::BTreeSet;

#[path = "support/mod.rs"]
mod support;

use greyhack_world_core::Database;
use greyhack_world_economy::{CoinRound, DailyUpkeep, Payment};
use greyhack_world_effects::{QUEUE_TABLES, Routine as _};
use greyhack_world_libraries::LibraryCheck;
use greyhack_world_npcs::NpcSwitch;
use greyhack_world_services::ServiceRestart;
use greyhack_world_storage::sql::fetch_column;
use greyhack_world_traces::{ActiveTraceRoutine, PassiveTraceRoutine};

use super::build_world_schema;
use crate::WorldDatabase;

#[tokio::test]
async fn should_create_exactly_the_registered_tables() {
    let database = Database::open_in_memory().await.unwrap();

    let created_tables = fetch_column::<String>(
        &database.connection(),
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' \
         AND name NOT LIKE '__turso_internal%'",
        (),
    )
    .await
    .unwrap();

    let registered_tables = build_world_schema().tables();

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
fn should_register_the_tables_of_every_routine_kind_after_the_queue() {
    let schema = build_world_schema();
    let tables = schema.tables();
    let find_position = |table: &str| tables.iter().position(|&name| name == table).unwrap();

    let queue = find_position(QUEUE_TABLES.tables()[0]);
    let kinds = [
        ServiceRestart::tables(),
        CoinRound::tables(),
        NpcSwitch::tables(),
        ActiveTraceRoutine::tables(),
        PassiveTraceRoutine::tables(),
        Payment::tables(),
        LibraryCheck::tables(),
        DailyUpkeep::tables(),
    ];

    assert_eq!(kinds.len(), 8);

    for set in kinds {
        assert!(schema.sets().contains(&set));

        for table in set.tables() {
            assert!(find_position(table) > queue);
        }
    }
}

#[test]
fn should_clear_the_rows_that_do_not_outlive_the_program_when_a_database_opens() {
    let schema = build_world_schema();

    let volatile = schema.volatile_sql();

    for table in [
        "mining_subscribers",
        "sniffer_subscribers",
        "flood_subscribers",
        "active_traces",
        "library_weakness_uses",
        "library_reporters",
        "computer_processes",
        "computer_sessions",
        "routines",
    ] {
        assert!(volatile.contains(&format!("DELETE FROM {table}")));
    }
}

#[test]
fn should_match_the_baseline_schema_except_for_the_domain_state_and_account_link_moves() {
    fn remove_comments(sql: &str) -> String {
        sql.lines()
            .map(|line| line.split_once("--").map_or(line, |(code, _)| code))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn parse_statements(sql: &str) -> BTreeSet<String> {
        remove_comments(sql)
            .split(';')
            .filter_map(|statement| {
                let start = statement.find("CREATE ").filter(|_| {
                    statement.contains("TABLE IF NOT EXISTS")
                        || statement.contains("INDEX IF NOT EXISTS")
                })?;
                let mut statement = statement[start..]
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");

                statement.push(';');

                Some(statement)
            })
            .collect()
    }

    let actual = parse_statements(&build_world_schema().sql());
    let schema_versions = actual
        .iter()
        .find(|statement| statement.starts_with("CREATE TABLE IF NOT EXISTS schema_versions "))
        .unwrap()
        .clone();
    let world_meta = actual
        .iter()
        .find(|statement| statement.starts_with("CREATE TABLE IF NOT EXISTS world_meta "))
        .unwrap()
        .clone();
    let traffic_state = actual
        .iter()
        .find(|statement| statement.starts_with("CREATE TABLE IF NOT EXISTS traffic_state "))
        .unwrap()
        .clone();
    let persons = actual
        .iter()
        .find(|statement| statement.starts_with("CREATE TABLE IF NOT EXISTS persons "))
        .unwrap()
        .clone();
    let person_banks = actual
        .iter()
        .find(|statement| statement.starts_with("CREATE TABLE IF NOT EXISTS person_banks "))
        .unwrap()
        .clone();
    let person_mail = actual
        .iter()
        .find(|statement| statement.starts_with("CREATE TABLE IF NOT EXISTS person_mail "))
        .unwrap()
        .clone();
    let mut expected_statements: BTreeSet<String> = support::BASELINE
        .iter()
        .map(|statement| {
            remove_comments(statement)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();

    expected_statements.insert(schema_versions);
    expected_statements.insert(world_meta);
    expected_statements.insert(traffic_state);

    let old_persons = expected_statements
        .iter()
        .find(|statement| statement.starts_with("CREATE TABLE IF NOT EXISTS persons "))
        .unwrap()
        .clone();

    expected_statements.remove(&old_persons);
    expected_statements.insert(persons.clone());
    expected_statements.insert(person_banks);
    expected_statements.insert(person_mail);

    let expected_tables = expected_statements
        .iter()
        .filter_map(|statement| {
            statement
                .strip_prefix("CREATE TABLE IF NOT EXISTS ")
                .map(|tail| tail.split(' ').next().unwrap().to_owned())
        })
        .collect::<BTreeSet<_>>();
    let actual_tables = build_world_schema().tables().into_iter().map(str::to_owned);

    assert_eq!(actual, expected_statements);
    assert_eq!(actual_tables.collect::<BTreeSet<_>>(), expected_tables);
    assert!(!persons.contains("REFERENCES"));
    assert!(!actual.contains(&old_persons));
    assert!(
        !actual.contains(
            &support::WORLD_META
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        )
    );
}

#[test]
fn should_declare_every_cross_domain_foreign_key_as_a_direct_dependency() {
    let schema = build_world_schema();
    let owners = schema
        .domains()
        .iter()
        .flat_map(|domain| {
            domain
                .tables
                .iter()
                .flat_map(move |set| set.tables().iter().map(move |table| (*table, domain.name)))
        })
        .collect::<std::collections::BTreeMap<_, _>>();

    for domain in schema.domains() {
        for set in &domain.tables {
            for reference in set.schema().split("REFERENCES ").skip(1) {
                let table = reference
                    .chars()
                    .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
                    .collect::<String>();
                let owner = owners
                    .get(table.as_str())
                    .unwrap_or_else(|| panic!("table `{table}` has no registered domain"));

                assert!(
                    *owner == domain.name || domain.dependencies.contains(owner),
                    "domain `{}` references `{table}` from `{owner}` without declaring it",
                    domain.name
                );
            }
        }
    }
}
