use std::collections::BTreeMap;

use greybel_test_support::future::block_on;
use greyhack_behaviour::{LogEntry, SYSTEM_LOG_PATH, SystemLog};
use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::{
    FileSnapshot, LanNodeKind, NetworkSnapshot,
};
use greyhack_world::World;

use super::intrinsics::{
    PROGRAM_NAME, run_in_snapshot_world_async, run_interactive_in_snapshot_world_async,
};
use super::parity::{
    Outcome, collect_game_outcomes, extract_game_error, normalize_output, without_users,
};

const PLAYER: &str = "<player>";
const TOKEN: &str = "<token>";

#[derive(Debug, PartialEq, Eq)]
pub struct NodeLog {
    pub log: SystemLog,
    pub minute: u64,
}

pub type NodeLogs = BTreeMap<String, NodeLog>;

#[derive(Debug, Default, PartialEq, Eq)]
struct Identity {
    players: Vec<String>,
    tokens: Vec<String>,
}

/// Normalize random player IDs and trace tokens only in entries added after the snapshot.
fn normalize(
    mut log: SystemLog,
    previous_entries: &[LogEntry],
    identity: &mut Identity,
) -> SystemLog {
    for (index, entry) in log.content_log.iter_mut().enumerate() {
        if previous_entries.get(index) == Some(entry) {
            continue;
        }

        assert!(
            entry.player_net_id.len() == 32
                && entry
                    .player_net_id
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()),
            "the player's ID is an MD5: {:?}",
            entry.player_net_id
        );
        assert!(
            entry.token_trace.len() == 36 && entry.token_trace.matches('-').count() == 4,
            "the trace token is a GUID: {:?}",
            entry.token_trace
        );

        if !identity.players.contains(&entry.player_net_id) {
            identity.players.push(entry.player_net_id.clone());
        }

        if !identity.tokens.contains(&entry.token_trace) {
            identity.tokens.push(entry.token_trace.clone());
        }

        PLAYER.clone_into(&mut entry.player_net_id);
        TOKEN.clone_into(&mut entry.token_trace);
    }

    log
}

fn find_log_file(files: &[FileSnapshot]) -> Option<&FileSnapshot> {
    files
        .iter()
        .find(|file| file.path == SYSTEM_LOG_PATH && !file.folder)
}

pub type Entries = BTreeMap<String, Vec<LogEntry>>;

pub fn collect_log_entries(snapshot: &NetworkSnapshot) -> Entries {
    snapshot
        .nodes
        .iter()
        .filter_map(|node| {
            let files = match &node.node {
                LanNodeKind::Router(router) => &router.files,
                LanNodeKind::Computer(computer) => &computer.files,
                LanNodeKind::Hub => return None,
            };
            let log = SystemLog::parse(&find_log_file(files)?.content)
                .expect("the game's log is a system log");

            Some((node.local_ip.clone(), log.content_log))
        })
        .collect()
}

pub fn collect_game_logs(snapshot: &NetworkSnapshot, previous_entries: &Entries) -> NodeLogs {
    let mut identity = Identity::default();
    let logs = snapshot
        .nodes
        .iter()
        .filter_map(|node| {
            let files = match &node.node {
                LanNodeKind::Router(router) => &router.files,
                LanNodeKind::Computer(computer) => &computer.files,
                LanNodeKind::Hub => return None,
            };
            let file = find_log_file(files)?;
            let log = SystemLog::parse(&file.content).expect("the game's log is a system log");

            let previous_entries = previous_entries
                .get(&*node.local_ip)
                .map_or(&[][..], Vec::as_slice);

            Some((
                node.local_ip.clone(),
                NodeLog {
                    log: normalize(log, previous_entries, &mut identity),
                    minute: file.timestamp / 60,
                },
            ))
        })
        .collect();

    assert!(identity.players.len() <= 1, "{identity:?}");
    assert!(identity.tokens.len() <= 1, "{identity:?}");

    logs
}

pub fn collect_world_logs(
    world: &World,
    snapshot: &NetworkSnapshot,
    previous_entries: &Entries,
) -> NodeLogs {
    let mut identity = Identity::default();
    let logs = snapshot
        .nodes
        .iter()
        .filter(|node| !matches!(node.node, LanNodeKind::Hub))
        .filter_map(|node| {
            let computer = block_on(
                world
                    .modules
                    .core
                    .networks
                    .routers
                    .find_computer_at(&snapshot.public_ip, &node.local_ip),
            )
            .expect("a read")?;
            let file = block_on(world.modules.core.files.lookup.find_file(
                computer,
                SYSTEM_LOG_PATH,
                false,
            ))
            .expect("a read")?;
            let log = SystemLog::parse(&file.data()?.content).expect("the world's log is a log");
            let previous_entries = previous_entries
                .get(&*node.local_ip)
                .map_or(&[][..], Vec::as_slice);

            Some((
                node.local_ip.clone(),
                NodeLog {
                    log: normalize(log, previous_entries, &mut identity),
                    minute: file.timestamp / 60,
                },
            ))
        })
        .collect();

    assert!(identity.players.len() <= 1, "{identity:?}");
    assert!(identity.tokens.len() <= 1, "{identity:?}");

    logs
}

pub async fn compare_logs(client: &TestClient, user: &str, script: &str) -> (Outcome, NodeLogs) {
    compare_typed_logs(client, user, script, &[]).await
}

pub async fn compare_typed_logs(
    client: &TestClient,
    user: &str,
    script: &str,
    inputs: &[String],
) -> (Outcome, NodeLogs) {
    let before_snapshot = client.network_state().await.expect("the network is read");
    let (terminal, error, world) = tokio::task::LocalSet::new()
        .run_until(async {
            if inputs.is_empty() {
                run_in_snapshot_world_async(script, user, &before_snapshot).await
            } else {
                run_interactive_in_snapshot_world_async(script, user, &before_snapshot, inputs)
                    .await
            }
        })
        .await;
    let expected_outcomes = without_users(vec![Outcome {
        script: script.to_owned(),
        is_failure: error.is_some(),
        output: error.is_none().then(|| normalize_output(&terminal)),
        error: error
            .filter(|error| *error != greybel_interpreter::RuntimeErrorKind::GameCrash.to_string()),
    }]);
    let actual_outcomes = if inputs.is_empty() {
        without_users(collect_game_outcomes(client, &[script]).await)
    } else {
        without_users(collect_game_interactive_outcomes(client, script, inputs).await)
    };
    let after_snapshot = client.network_state().await.expect("the network is read");
    let previous_entries = collect_log_entries(&before_snapshot);
    let actual_logs = collect_game_logs(&after_snapshot, &previous_entries);

    assert_eq!(actual_outcomes, expected_outcomes, "{script}");
    assert_eq!(
        actual_logs,
        collect_world_logs(&world, &before_snapshot, &previous_entries),
        "{script}"
    );

    (
        actual_outcomes.into_iter().next().expect("one outcome"),
        actual_logs,
    )
}

pub const LOG_DATE: &str = "print shell.host_computer.File(\"/var/system.log\").date";

pub fn build_connect_script(address: &str, port: u16, user: &str, password: &str) -> String {
    format!(
        "shell = get_shell.connect_service(\"{address}\", {port}, \"{user}\", \"{password}\", \"ssh\")"
    )
}

pub async fn collect_game_interactive_outcomes(
    client: &TestClient,
    script: &str,
    inputs: &[String],
) -> Vec<Outcome> {
    let result = client
        .execute_interactive(
            script,
            "/project/test.src",
            "/project",
            PROGRAM_NAME,
            inputs,
        )
        .await
        .unwrap_or_else(|error| panic!("{script}: {error}"));
    let output = result.output.clone();

    vec![Outcome {
        script: script.to_owned(),
        is_failure: result.is_failed,
        error: result
            .is_failed
            .then(|| extract_game_error(&output))
            .flatten(),
        output: (!result.is_failed).then(|| normalize_output(&output)),
    }]
}
