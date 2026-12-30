//! A restart ends the running script, so subsequent scripts observe its world changes.

use std::rc::Rc;

use greybel_interpreter::{InterpreterOptions, RuntimeErrorKind, Stdout};
use greybel_test_support::editor::io::MarkedStdout;
use greybel_test_support::greyhack::{run_in_server_at_path, run_in_server_at_safe_terminal};
use greybel_test_support::interpreter::create_constant_clock;
use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::NetworkSnapshot;
use greyhack_world::WorldDatabase;
use greyhack_world_core::Database;
use greyhack_world_operations::WorldServer;

use super::intrinsics::{PROGRAM_NAME, build_world_from_snapshot};
use super::parity::{Outcome, extract_game_error, normalize_output};

#[derive(Clone, Copy)]
pub enum Phase<'a> {
    Script(&'a str),
    TerminalScript(&'a str, bool),
    Restart { safe_mode: bool },
}

pub async fn compare_with_restarts(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    phases: &[Phase<'_>],
) -> Vec<Outcome> {
    let expected_runs = std::thread::scope(|scope| {
        scope
            .spawn(|| run_in_snapshot(user, snapshot, phases))
            .join()
            .expect("the intrinsics run")
    });
    let expected_outcomes: Vec<Outcome> = phases
        .iter()
        .filter_map(|phase| match phase {
            Phase::Script(script) | Phase::TerminalScript(script, _) => Some(*script),
            Phase::Restart { .. } => None,
        })
        .zip(expected_runs)
        .map(|(script, (output, error))| Outcome {
            script: script.to_owned(),
            is_failure: error.is_some(),
            output: error.is_none().then(|| normalize_output(&output)),
            error: error.filter(|error| *error != RuntimeErrorKind::GameCrash.to_string()),
        })
        .collect();
    let mut actual_outcomes = Vec::new();

    for phase in phases {
        match phase {
            Phase::Script(script) | Phase::TerminalScript(script, _) => {
                let result = match phase {
                    Phase::TerminalScript(_, safe_terminal) => {
                        client
                            .execute_in_terminal(
                                script,
                                "/project/test.src",
                                "/project",
                                PROGRAM_NAME,
                                *safe_terminal,
                            )
                            .await
                    }
                    _ => {
                        client
                            .execute(script, "/project/test.src", "/project", PROGRAM_NAME)
                            .await
                    }
                }
                .unwrap_or_else(|error| panic!("{script}: {error}"));
                let output = result.output.clone();

                actual_outcomes.push(Outcome {
                    script: (*script).to_owned(),
                    is_failure: result.is_failed,
                    error: result
                        .is_failed
                        .then(|| extract_game_error(&output))
                        .flatten(),
                    output: (!result.is_failed).then(|| normalize_output(&output)),
                });
            }
            Phase::Restart { safe_mode } => {
                client
                    .reboot_player(*safe_mode)
                    .await
                    .unwrap_or_else(|error| panic!("the player's computer restarts: {error}"));
            }
        }
    }

    assert_eq!(actual_outcomes, expected_outcomes);

    actual_outcomes
}

fn run_in_snapshot(
    user: &str,
    snapshot: &NetworkSnapshot,
    phases: &[Phase<'_>],
) -> Vec<(String, Option<String>)> {
    let world = build_world_from_snapshot(user, snapshot);

    greybel_test_support::local::run_local(async move {
        let server = WorldServer::with_database(
            world,
            Database::open_in_memory()
                .await
                .expect("an in-memory database"),
            create_constant_clock(),
        )
        .await
        .expect("the world is written to the database");
        let path = format!("/home/{user}/{PROGRAM_NAME}");
        let mut outcomes = Vec::new();

        for phase in phases {
            match phase {
                Phase::Script(script) | Phase::TerminalScript(script, _) => {
                    let stdout = Rc::new(MarkedStdout::default());
                    let options = InterpreterOptions {
                        stdout: Rc::clone(&stdout) as Rc<dyn Stdout>,
                        ..InterpreterOptions::new(Rc::new(duplex_scheduler::TokioScheduler::new()))
                    };
                    let safe_terminal = match phase {
                        Phase::TerminalScript(_, safe_terminal) => *safe_terminal,
                        _ => {
                            let world = server.world().await;

                            world
                                .modules
                                .core
                                .computers
                                .processes
                                .is_in_safe_mode(world.handle.player())
                                .await
                                .expect("the processes are read")
                        }
                    };
                    let error = if safe_terminal {
                        run_in_server_at_safe_terminal(&server, script, user, true, &path, options)
                            .await
                    } else {
                        run_in_server_at_path(&server, script, user, true, &path, options).await
                    };

                    outcomes.push((stdout.terminal_text(), error));
                }
                Phase::Restart { safe_mode } => {
                    server
                        .change_world(async |world| {
                            assert!(
                                world
                                    .modules
                                    .core
                                    .computers
                                    .processes
                                    .reboot_player(*safe_mode)
                                    .await
                                    .expect("the player's computer restarts")
                            );
                        })
                        .await;
                }
            }
        }

        outcomes
    })
}
