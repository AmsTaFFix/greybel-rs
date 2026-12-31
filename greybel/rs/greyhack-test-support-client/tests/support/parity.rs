use std::future::Future;
use std::sync::Arc;

use greybel_interpreter::RuntimeErrorKind;
use greyhack_test_support_client::protocol::test_support::NetworkSnapshot;
use greyhack_test_support_client::{ExecutionStep, TestClient};

use super::intrinsics::{
    PROGRAM_NAME, run_interactive_action_in_snapshot, run_interactive_in_snapshot,
    run_many_in_snapshot, run_many_in_snapshot_real_time, run_many_in_snapshot_with_floods,
    run_many_in_snapshot_with_wait_clock, run_many_in_snapshots, run_many_on_new_player,
    run_pair_in_snapshot,
};

#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub script: String,
    pub is_failure: bool,
    pub output: Option<String>,
    pub error: Option<String>,
}

pub fn extract_game_error(output: &str) -> Option<String> {
    let message = output.lines().find_map(|line| {
        line.strip_prefix("<color=red>Runtime Error: ")?
            .strip_suffix("</color>")
    })?;
    let message = match message.rfind(" [") {
        Some(at) if message.ends_with(']') => &message[..at],
        _ => message,
    };

    Some(message.trim_end().to_owned())
}

/// `ScriptRunner` disables the call stack that Greybel's hook prints.
pub fn normalize_output(output: &str) -> String {
    let mut is_call_stack = false;

    output
        .split('\n')
        .filter(|line| {
            let is_frame =
                is_call_stack && line.starts_with("<color=red>  ") && line.ends_with("</color>");

            is_call_stack = is_frame || line.starts_with("<color=red>Runtime Error: ");

            !is_frame
        })
        .map(|line| {
            let counts = line
                .strip_prefix("Read ")
                .and_then(|remainder| remainder.strip_suffix(" ACKs)"))
                .and_then(|remainder| remainder.split_once(" packets (got "));

            match counts {
                Some((packets, acks))
                    if packets.bytes().all(|byte| byte.is_ascii_digit())
                        && acks.bytes().all(|byte| byte.is_ascii_digit()) =>
                {
                    "Read <packets> packets (got <acks> ACKs)"
                }
                _ => line,
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub async fn collect_game_outcomes(client: &TestClient, scripts: &[&str]) -> Vec<Outcome> {
    let mut outcomes = Vec::with_capacity(scripts.len());

    for script in scripts {
        let result = client
            .execute(script, "/project/test.src", "/project", PROGRAM_NAME)
            .await
            .unwrap_or_else(|error| panic!("{script}: {error}"));

        let output = result.output.clone();

        outcomes.push(Outcome {
            script: (*script).to_owned(),
            is_failure: result.is_failed,
            error: result
                .is_failed
                .then(|| extract_game_error(&output))
                .flatten(),
            output: (!result.is_failed).then(|| normalize_output(&output)),
        });
    }

    outcomes
}

pub async fn compare_interactive(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    script: &str,
    inputs: &[String],
) {
    let (output, error) = std::thread::scope(|scope| {
        scope
            .spawn(|| run_interactive_in_snapshot(script, user, snapshot, inputs))
            .join()
            .expect("the interactive intrinsics run")
    });
    let expected_outcome = Outcome {
        script: script.to_owned(),
        is_failure: error.is_some(),
        output: error.is_none().then(|| normalize_output(&output)),
        error: error.filter(|error| *error != RuntimeErrorKind::GameCrash.to_string()),
    };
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
    let actual_outcome = Outcome {
        script: script.to_owned(),
        is_failure: result.is_failed,
        error: result
            .is_failed
            .then(|| extract_game_error(&output))
            .flatten(),
        output: (!result.is_failed).then(|| normalize_output(&output)),
    };

    assert_eq!(actual_outcome, expected_outcome);
}

pub async fn compare_interactive_action<F>(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    script: &str,
    inputs: &[String],
    mirror_action: Arc<dyn Fn(&greyhack_world::World) + Send + Sync>,
    mut game_action: impl FnMut() -> F,
) where
    F: Future<Output = ()> + Send,
{
    let (output, error) = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                run_interactive_action_in_snapshot(script, user, snapshot, inputs, mirror_action)
            })
            .join()
            .expect("the interactive action run")
    });
    let expected_outcome = Outcome {
        script: script.to_owned(),
        is_failure: error.is_some(),
        output: error.is_none().then(|| normalize_output(&output)),
        error: error.filter(|error| *error != RuntimeErrorKind::GameCrash.to_string()),
    };
    let mut step = client
        .execute_until_input(script, "/project/test.src", "/project", PROGRAM_NAME)
        .await
        .unwrap_or_else(|error| panic!("{script}: {error}"));
    let mut inputs = inputs.iter();
    let result = loop {
        match step {
            ExecutionStep::Input => {
                game_action().await;
                step = client
                    .type_input(inputs.next().map_or("", String::as_str))
                    .await
                    .unwrap_or_else(|error| panic!("{script}: {error}"));
            }
            ExecutionStep::End(result) => break result,
        }
    };
    let output = result.output.clone();
    let actual_outcome = Outcome {
        script: script.to_owned(),
        is_failure: result.is_failed,
        error: result
            .is_failed
            .then(|| extract_game_error(&output))
            .flatten(),
        output: (!result.is_failed).then(|| normalize_output(&output)),
    };

    assert_eq!(actual_outcome, expected_outcome);
}

pub async fn collect_game_pair_outcomes(client: &TestClient, scripts: [&str; 2]) -> [Outcome; 2] {
    let result = client
        .execute_pair(
            scripts[0],
            scripts[1],
            "/project/test.src",
            "/project",
            PROGRAM_NAME,
        )
        .await
        .unwrap_or_else(|error| panic!("{scripts:?}: {error}"));
    let results = [
        (result.first_output, result.is_first_failed),
        (result.second_output, result.is_second_failed),
    ];

    results
        .into_iter()
        .enumerate()
        .map(|(index, (output, is_failure))| {
            let output = output.clone();

            Outcome {
                script: scripts[index].to_owned(),
                is_failure,
                error: is_failure.then(|| extract_game_error(&output)).flatten(),
                output: (!is_failure).then(|| normalize_output(&output)),
            }
        })
        .collect::<Vec<_>>()
        .try_into()
        .expect("two outcomes")
}

pub fn collect_intrinsics_outcomes(scripts: &[&str], user: &str) -> Vec<Outcome> {
    collect_outcomes(scripts, |scripts| run_many_on_new_player(scripts, user))
}

/// Mirrors NPCs, the date and the economy because NPC logins affect active users, phones and administrators.
pub fn collect_snapshot_outcomes(
    scripts: &[&str],
    user: &str,
    snapshot: &NetworkSnapshot,
) -> Vec<Outcome> {
    collect_outcomes(scripts, |scripts| {
        run_many_in_snapshot(scripts, user, snapshot)
    })
}

fn collect_outcomes(
    scripts: &[&str],
    run: impl Fn(&[&str]) -> Vec<(String, Option<String>)> + Sync,
) -> Vec<Outcome> {
    // On a thread of its own: the run blocks on its own executor, which can't run inside the test's runtime.
    let results = std::thread::scope(|scope| {
        scope
            .spawn(|| run(scripts))
            .join()
            .expect("the intrinsics run")
    });

    build_outcomes_from_runs(scripts, results)
}

pub fn build_outcomes_from_runs(
    scripts: &[&str],
    results: Vec<(String, Option<String>)>,
) -> Vec<Outcome> {
    scripts
        .iter()
        .zip(results)
        .map(|(script, (output, error))| Outcome {
            script: (*script).to_owned(),
            is_failure: error.is_some(),
            output: error.is_none().then(|| normalize_output(&output)),
            error: error.filter(|error| *error != RuntimeErrorKind::GameCrash.to_string()),
        })
        .collect()
}

fn collect_real_time_snapshot_outcomes(
    scripts: &[&str],
    user: &str,
    snapshot: &NetworkSnapshot,
) -> Vec<Outcome> {
    collect_outcomes(scripts, |scripts| {
        run_many_in_snapshot_real_time(scripts, user, snapshot)
    })
}

pub async fn compare_in_snapshot(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    scripts: &[String],
) -> Vec<Outcome> {
    let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
    let expected_outcomes = collect_snapshot_outcomes(&scripts, user, snapshot);

    let actual_outcomes = collect_game_outcomes(client, &scripts).await;

    assert_eq!(actual_outcomes, expected_outcomes);

    actual_outcomes
}

pub async fn compare_with_label(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    label: &str,
    scripts: &[String],
) -> Vec<Outcome> {
    let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
    let expected_outcomes = collect_snapshot_outcomes(&scripts, user, snapshot);
    let actual_outcomes = collect_game_outcomes(client, &scripts).await;

    assert_eq!(actual_outcomes, expected_outcomes, "{label}");

    actual_outcomes
}

pub async fn compare_with_label_and_networks(
    client: &TestClient,
    user: &str,
    base: &NetworkSnapshot,
    additional: &[NetworkSnapshot],
    label: &str,
    script: &str,
) {
    let expected_outcomes = collect_outcomes(&[script], |scripts| {
        run_many_in_snapshots(scripts, user, base, additional)
    });
    let actual_outcomes = collect_game_outcomes(client, &[script]).await;

    assert_eq!(actual_outcomes, expected_outcomes, "{label}");
}

pub async fn compare_with_floods(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    scripts: &[String],
    floods: &[(String, String, u32)],
) -> Vec<Outcome> {
    compare_with_floods_and_label(client, user, snapshot, "flooded", scripts, floods).await
}

pub async fn compare_with_floods_and_label(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    label: &str,
    scripts: &[String],
    floods: &[(String, String, u32)],
) -> Vec<Outcome> {
    let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
    let expected_outcomes = collect_outcomes(&scripts, |scripts| {
        run_many_in_snapshot_with_floods(scripts, user, snapshot, floods)
    });

    let actual_outcomes = collect_game_outcomes(client, &scripts).await;

    assert_eq!(actual_outcomes, expected_outcomes, "{label}");

    actual_outcomes
}

pub async fn compare_pair_in_snapshot(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    scripts: [&str; 2],
) {
    compare_pair_with_label(client, user, snapshot, "concurrent pair", scripts).await;
}

pub async fn compare_pair_with_label(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    label: &str,
    scripts: [&str; 2],
) {
    let expected_outcomes = std::thread::scope(|scope| {
        scope
            .spawn(|| run_pair_in_snapshot(scripts[0], scripts[1], user, snapshot))
            .join()
            .expect("the concurrent intrinsics run")
    });
    let expected_outcomes =
        expected_outcomes
            .into_iter()
            .enumerate()
            .map(|(index, (output, error))| Outcome {
                script: scripts[index].to_owned(),
                is_failure: error.is_some(),
                output: error.is_none().then(|| normalize_output(&output)),
                error: error.filter(|error| *error != RuntimeErrorKind::GameCrash.to_string()),
            });
    let actual_outcomes = collect_game_pair_outcomes(client, scripts).await;

    assert_eq!(
        actual_outcomes.into_iter().collect::<Vec<_>>(),
        expected_outcomes.collect::<Vec<_>>(),
        "{label}"
    );
}

pub async fn compare_with_wait_clock(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    scripts: &[String],
) -> Vec<Outcome> {
    let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
    let expected_outcomes = collect_outcomes(&scripts, |scripts| {
        run_many_in_snapshot_with_wait_clock(scripts, user, snapshot)
    });
    let actual_outcomes = collect_game_outcomes(client, &scripts).await;

    assert_eq!(actual_outcomes, expected_outcomes);

    actual_outcomes
}

pub async fn compare_in_real_time(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    scripts: &[String],
) -> Vec<Outcome> {
    let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
    let expected_outcomes = collect_real_time_snapshot_outcomes(&scripts, user, snapshot);

    let actual_outcomes = collect_game_outcomes(client, &scripts).await;

    assert_eq!(actual_outcomes, expected_outcomes);

    actual_outcomes
}

const PRIVILEGES: &str = "Privileges obtained from user: ";

const CREDENTIALS: &str = "Computer obtained with credentials from user: ";

const PASSWORD: &str = "error: can't change password for user ";

pub async fn compare_in_any_user(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    scripts: &[String],
) -> Vec<Outcome> {
    let scripts: Vec<&str> = scripts.iter().map(String::as_str).collect();
    let expected_outcomes = without_users(collect_snapshot_outcomes(&scripts, user, snapshot));

    let actual_outcomes = without_users(collect_game_outcomes(client, &scripts).await);

    assert_eq!(actual_outcomes, expected_outcomes);

    actual_outcomes
}

pub fn without_users(outcomes: Vec<Outcome>) -> Vec<Outcome> {
    outcomes
        .into_iter()
        .map(|mut outcome| {
            outcome.output = outcome.output.map(|output| {
                output
                    .split('\n')
                    .map(without_user)
                    .collect::<Vec<_>>()
                    .join("\n")
            });

            outcome
        })
        .collect()
}

fn without_user(line: &str) -> String {
    if let Some(prefix) = [PRIVILEGES, CREDENTIALS]
        .into_iter()
        .find(|prefix| line.starts_with(prefix))
    {
        return prefix.to_owned();
    }

    match line
        .strip_prefix(PASSWORD)
        .and_then(|remainder| remainder.split_once(". "))
    {
        Some((_, suffix)) => format!("{PASSWORD}. {suffix}"),
        None => line.to_owned(),
    }
}

/// Fails when a script failed, so a comparison of two equal failures can't pass for the wrong reason.
pub fn assert_success(outcomes: &[Outcome]) {
    assert!(
        outcomes.iter().all(|outcome| !outcome.is_failure),
        "{outcomes:?}"
    );
}

/// Empty first or last lines indicate `ping_port` returned no port object.
pub fn assert_port_info_lines(output: Option<&str>) {
    let output = output.expect("a script that succeeded has output");
    let lines: Vec<&str> = output.trim_end_matches('\n').split('\n').collect();

    assert!(
        lines.first().is_some_and(|line| !line.is_empty())
            && lines.last().is_some_and(|line| !line.is_empty()),
        "port_info printed nothing: {output:?}"
    );
}
