use std::rc::Rc;

use greybel_interpreter::{InputFuture, InterpreterOptions, Key, RuntimeErrorKind, Stdin, Stdout};
use greybel_test_support::editor::io::MarkedStdout;
use greybel_test_support::greyhack::run_in_server_at_path;
use greybel_test_support::interpreter::create_constant_clock;
use greyhack_test_support_client::protocol::test_support::NetworkSnapshot;
use greyhack_test_support_client::{ExecutionStep, TestClient};
use greyhack_world::{World, WorldDatabase};
use greyhack_world_core::Database;
use greyhack_world_operations::WorldServer;
use tokio::sync::{mpsc, oneshot};

use super::intrinsics::{PROGRAM_NAME, build_world_from_snapshot};
use super::parity::{Outcome, extract_game_error, normalize_output};

pub enum WorldChange {
    AdvanceClock(u64),
    BreakKernel { local_ip: String },
}

pub struct Step {
    pub changes: Vec<WorldChange>,
    pub input: String,
}

impl Step {
    pub fn new(changes: Vec<WorldChange>, input: &str) -> Self {
        Self {
            changes,
            input: input.to_owned(),
        }
    }
}

pub async fn compare_step_execution(
    client: &TestClient,
    user: &str,
    snapshot: &NetworkSnapshot,
    script: &str,
    steps: &[Step],
) -> Outcome {
    let (output, error) = std::thread::scope(|scope| {
        scope
            .spawn(|| run_steps_in_snapshot(script, user, snapshot, steps))
            .join()
            .expect("the stepped intrinsics run")
    });
    let expected_outcome = Outcome {
        script: script.to_owned(),
        is_failure: error.is_some(),
        output: error.is_none().then(|| normalize_output(&output)),
        error: error.filter(|error| *error != RuntimeErrorKind::GameCrash.to_string()),
    };
    let result = run_game_steps(client, script, steps).await;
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

    actual_outcome
}

async fn run_game_steps(
    client: &TestClient,
    script: &str,
    steps: &[Step],
) -> greyhack_test_support_client::protocol::test_support::ExecutionResultReply {
    let fail = |error| panic!("{script}: {error}");
    let mut step = client
        .execute_until_input(script, "/project/test.src", "/project", PROGRAM_NAME)
        .await
        .unwrap_or_else(fail);
    let mut steps = steps.iter();

    loop {
        match step {
            ExecutionStep::End(result) => return result,
            ExecutionStep::Input => {
                let next = steps
                    .next()
                    .expect("a step for each input the script waits for");

                for change in &next.changes {
                    change_game(client, change).await;
                }

                step = client.type_input(&next.input).await.unwrap_or_else(fail);
            }
        }
    }
}

async fn change_game(client: &TestClient, change: &WorldChange) {
    match change {
        WorldChange::AdvanceClock(seconds) => {
            client.advance_clock(*seconds).await.unwrap();
        }
        WorldChange::BreakKernel { local_ip } => {
            client.write_router_kernel(local_ip, "{}").await.unwrap();
        }
    }
}

async fn change_world(world: &World, snapshot: &NetworkSnapshot, change: &WorldChange) {
    match change {
        WorldChange::AdvanceClock(seconds) => {
            world.tick(*seconds).await.expect("the clock moves");
        }
        WorldChange::BreakKernel { local_ip } => {
            let router = world
                .modules
                .core
                .networks
                .routers
                .find_computer_at(&snapshot.public_ip, local_ip)
                .await
                .expect("the device is read")
                .expect("the device");
            let kernel = world
                .modules
                .core
                .files
                .lookup
                .find_file(router, "/lib/kernel_router.so", false)
                .await
                .expect("the kernel is read")
                .expect("the device's kernel");

            world
                .modules
                .libraries
                .generator
                .set_full_library_of(&kernel, None)
                .await
                .expect("the kernel is replaced");
        }
    }
}

pub struct SteppedStdin {
    pub requests: mpsc::UnboundedSender<oneshot::Sender<String>>,
}

impl SteppedStdin {
    fn request_line(&self) -> InputFuture<String> {
        let (reply, line) = oneshot::channel();
        let send_success = self.requests.send(reply).is_ok();

        Box::pin(async move {
            Ok(if send_success {
                line.await.unwrap_or_default()
            } else {
                String::new()
            })
        })
    }
}

impl Stdin for SteppedStdin {
    fn read_line(&self, _prompt: &str, _echo: greybel_interpreter::Echo) -> InputFuture<String> {
        self.request_line()
    }

    fn read_key(&self, _prompt: &str) -> InputFuture<Key> {
        let line = self.request_line();

        Box::pin(async move { Ok(line.await?.chars().next().map_or(Key::Enter, Key::Char)) })
    }

    fn try_read_key(&self, _prompt: &str) -> InputFuture<Option<Key>> {
        Box::pin(std::future::ready(Ok(None)))
    }
}

fn run_steps_in_snapshot(
    script: &str,
    user: &str,
    snapshot: &NetworkSnapshot,
    steps: &[Step],
) -> (String, Option<String>) {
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
        let stdout = Rc::new(MarkedStdout::default());
        let (requests, mut input_requests) = mpsc::unbounded_channel();
        let options = InterpreterOptions {
            stdout: Rc::clone(&stdout) as Rc<dyn Stdout>,
            stdin: Rc::new(SteppedStdin { requests }),
            ..InterpreterOptions::new(Rc::new(duplex_scheduler::TokioScheduler::new()))
        };
        let path = format!("/home/{user}/{PROGRAM_NAME}");
        let driver = async {
            for step in steps {
                let Some(reply) = input_requests.recv().await else {
                    break;
                };

                server
                    .change_world(async |world| {
                        for change in &step.changes {
                            change_world(world, snapshot, change).await;
                        }
                    })
                    .await;

                let _ = reply.send(step.input.clone());
            }
        };
        let (error, ()) = tokio::join!(
            run_in_server_at_path(&server, script, user, true, &path, options),
            driver
        );

        (stdout.terminal_text(), error)
    })
}
