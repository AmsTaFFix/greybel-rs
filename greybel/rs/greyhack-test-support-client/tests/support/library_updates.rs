use std::rc::Rc;

use greybel_interpreter::{InterpreterOptions, RuntimeErrorKind, Stdout};
use greybel_test_support::editor::io::MarkedStdout;
use greybel_test_support::future::block_on;
use greybel_test_support::greyhack::{run_in_server_at_path, run_on_host_at};
use greybel_test_support::interpreter::{create_constant_clock, create_constant_clock_options};
use greyhack_test_support_client::TestClient;
use greyhack_test_support_client::protocol::test_support::{GuildsReply, NetworkSnapshot};
use greyhack_world::WorldDatabase;
use greyhack_world_core::Database;
use greyhack_world_libraries::LibraryReportFailure;
use greyhack_world_operations::WorldServer;

use super::intrinsics::{PROGRAM_NAME, build_world_from_snapshot};
use super::mirror::parse_library;
use super::parity::{Outcome, extract_game_error, normalize_output};
use super::parity_guilds::build_mirrored_world;

pub async fn compare_after_report(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    name: &str,
    newest_library: &str,
    guilds: Option<&GuildsReply>,
    scripts: &[String],
) -> Vec<Outcome> {
    let public_ip = snapshot.public_ip.clone();

    let is_report_empty = client
        .report_library_update(&public_ip, name)
        .await
        .expect("the game reports the library")
        .content
        .is_empty();

    let mut actual_outcomes = Vec::new();
    let mut expected_outcomes = Vec::new();

    for script in scripts {
        let result = client
            .execute(script, "/project/test.src", "/project", PROGRAM_NAME)
            .await
            .unwrap_or_else(|error| panic!("{script}: {error}"));
        let output = result.output.clone();

        actual_outcomes.push(Outcome {
            script: script.clone(),
            is_failure: result.is_failed,
            error: result
                .is_failed
                .then(|| extract_game_error(&output))
                .flatten(),
            output: (!result.is_failed).then(|| normalize_output(&output)),
        });

        // On a thread of its own: the run blocks on its own executor, which can't run inside the test's runtime.
        let (output, error) =
            std::thread::scope(|scope| {
                scope
                    .spawn(|| {
                        let world = match guilds {
                            Some(reply) => build_mirrored_world(user, snapshot, reply),
                            None => build_world_from_snapshot(user, snapshot),
                        };

                        block_on(
                            world.modules.libraries.updates.register_library(
                                &parse_library(newest_library).expect("a library"),
                            ),
                        )
                        .expect("the game's newest library is registered");

                        let report_result = block_on(
                            world
                                .modules
                                .libraries
                                .updates
                                .report_library_update(&public_ip, name),
                        )
                        .expect("the update is reported")
                        .expect("a network");

                        assert_eq!(
                            report_result,
                            if is_report_empty {
                                Err(LibraryReportFailure::AdminRestoreOff)
                            } else {
                                Ok(())
                            }
                        );

                        let path = format!("/home/{user}/{PROGRAM_NAME}");
                        let run = run_on_host_at(
                            script,
                            world,
                            user,
                            true,
                            &path,
                            create_constant_clock_options(),
                        );

                        (run.terminal, run.error)
                    })
                    .join()
                    .expect("the intrinsics run")
            });

        expected_outcomes.push(Outcome {
            script: script.clone(),
            is_failure: error.is_some(),
            output: error.is_none().then(|| normalize_output(&output)),
            error: error.filter(|error| *error != RuntimeErrorKind::GameCrash.to_string()),
        });
    }

    assert_eq!(actual_outcomes, expected_outcomes);

    actual_outcomes
}

#[derive(Clone, Copy)]
pub enum ReportPhase<'a> {
    Script(&'a str),
    Report(&'a str, &'a str),
}

pub async fn compare_with_reports(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    phases: &[ReportPhase<'_>],
) -> Vec<Outcome> {
    let mut actual_outcomes = Vec::new();

    for phase in phases {
        match phase {
            ReportPhase::Script(script) => {
                let result = client
                    .execute(script, "/project/test.src", "/project", PROGRAM_NAME)
                    .await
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
            ReportPhase::Report(name, _) => {
                assert!(
                    !client
                        .report_library_update(&snapshot.public_ip, name)
                        .await
                        .expect("the game reports the library")
                        .content
                        .is_empty(),
                    "the game's administrator updates {name}"
                );
            }
        }
    }

    let expected_runs = std::thread::scope(|scope| {
        scope
            .spawn(|| run_reports_in_snapshot(user, snapshot, phases))
            .join()
            .expect("the intrinsics run")
    });
    let expected_outcomes: Vec<Outcome> = phases
        .iter()
        .filter_map(|phase| match phase {
            ReportPhase::Script(script) => Some(*script),
            ReportPhase::Report(..) => None,
        })
        .zip(expected_runs)
        .map(|(script, (output, error))| Outcome {
            script: script.to_owned(),
            is_failure: error.is_some(),
            output: error.is_none().then(|| normalize_output(&output)),
            error: error.filter(|error| *error != RuntimeErrorKind::GameCrash.to_string()),
        })
        .collect();

    assert_eq!(actual_outcomes, expected_outcomes);

    actual_outcomes
}

fn run_reports_in_snapshot(
    user: &str,
    snapshot: &NetworkSnapshot,
    phases: &[ReportPhase<'_>],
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
                ReportPhase::Script(script) => {
                    let stdout = Rc::new(MarkedStdout::default());
                    let options = InterpreterOptions {
                        stdout: Rc::clone(&stdout) as Rc<dyn Stdout>,
                        ..InterpreterOptions::new(Rc::new(duplex_scheduler::TokioScheduler::new()))
                    };
                    let error =
                        run_in_server_at_path(&server, script, user, true, &path, options).await;

                    outcomes.push((stdout.terminal_text(), error));
                }
                ReportPhase::Report(name, content) => {
                    server
                        .change_world(async |world| {
                            let updates = &world.modules.libraries.updates;

                            updates
                                .register_library(&parse_library(content).expect("a library"))
                                .await
                                .expect("the game's newest library is registered");

                            assert_eq!(
                                updates
                                    .report_library_update(&snapshot.public_ip, name)
                                    .await
                                    .expect("the update is reported"),
                                Some(Ok(()))
                            );
                        })
                        .await;
                }
            }
        }

        outcomes
    })
}
