use std::rc::Rc;

use greybel_interpreter::{InterpreterError, InterpreterOptions, Stdout};
use greyhack_world::{World, WorldDatabase};
use greyhack_world_core::Database;
use greyhack_world_operations::WorldServer;
use greyscript_intrinsics::{GreyHackError, GreyHackInterpreter, ServerConnection};

use crate::editor::io::MarkedStdout;
use crate::interpreter::{create_constant_clock, create_inline_provider};
use crate::local::run_local;

pub struct HostRun {
    pub output: String,
    pub terminal: String,
    pub error: Option<String>,
    pub world: World,
}

pub fn run_on_host(
    code: &str,
    world: World,
    user: &str,
    admin: bool,
    options: InterpreterOptions,
) -> HostRun {
    run_on_host_with_capacity(code, world, user, admin, options, ())
}

pub fn run_on_host_at_with_loaded_options(
    code: &str,
    world: World,
    user: &str,
    admin: bool,
    path: &str,
    make_options: impl FnOnce(World) -> InterpreterOptions,
) -> HostRun {
    run_local(async move {
        let stdout = Rc::new(MarkedStdout::default());
        let server = WorldServer::new(world, create_constant_clock())
            .await
            .expect("the live world server starts");
        let loaded_world = server.world_clone().await;
        let options = InterpreterOptions {
            stdout: Rc::clone(&stdout) as Rc<dyn Stdout>,
            ..make_options(loaded_world)
        };
        let error = run_program(&server, code, user, admin, (Some(path), false), options).await;
        let world = server.world_clone().await;

        HostRun {
            output: stdout.text(),
            terminal: stdout.terminal_text(),
            error,
            world,
        }
    })
}

pub fn run_on_host_at(
    code: &str,
    world: World,
    user: &str,
    admin: bool,
    path: &str,
    options: InterpreterOptions,
) -> HostRun {
    run_on_server(code, world, user, admin, Some(path), options)
}

pub async fn run_on_host_at_async(
    code: &str,
    world: World,
    user: &str,
    admin: bool,
    path: &str,
    options: InterpreterOptions,
) -> HostRun {
    run_on_terminal_server_async(code, world, user, admin, (Some(path), false), options).await
}

pub fn run_on_host_with_capacity(
    code: &str,
    world: World,
    user: &str,
    admin: bool,
    options: InterpreterOptions,
    _capacity: (),
) -> HostRun {
    run_on_server(code, world, user, admin, None, options)
}

pub fn run_on_host_in_safe_terminal(
    code: &str,
    world: World,
    user: &str,
    admin: bool,
    options: InterpreterOptions,
) -> HostRun {
    run_on_terminal_server(code, world, user, admin, (None, true), options)
}

fn run_on_server(
    code: &str,
    world: World,
    user: &str,
    admin: bool,
    path: Option<&str>,
    options: InterpreterOptions,
) -> HostRun {
    run_on_terminal_server(code, world, user, admin, (path, false), options)
}

fn run_on_terminal_server(
    code: &str,
    world: World,
    user: &str,
    admin: bool,
    (path, safe_terminal): (Option<&str>, bool),
    options: InterpreterOptions,
) -> HostRun {
    run_local(run_on_terminal_server_async(
        code,
        world,
        user,
        admin,
        (path, safe_terminal),
        options,
    ))
}

async fn run_on_terminal_server_async(
    code: &str,
    world: World,
    user: &str,
    admin: bool,
    (path, safe_terminal): (Option<&str>, bool),
    options: InterpreterOptions,
) -> HostRun {
    let stdout = Rc::new(MarkedStdout::default());
    let options = InterpreterOptions {
        stdout: Rc::clone(&stdout) as Rc<dyn Stdout>,
        ..options
    };

    {
        let server = WorldServer::with_database(
            world,
            Database::open_in_memory()
                .await
                .expect("an in-memory database"),
            create_constant_clock(),
        )
        .await
        .expect("the world is written to the database");

        let error = run_program(&server, code, user, admin, (path, safe_terminal), options).await;
        let world = World::load(server.database().expect("a database"))
            .await
            .expect("the world loads");

        HostRun {
            output: stdout.text(),
            terminal: stdout.terminal_text(),
            error,
            world,
        }
    }
}

pub async fn run_in_server(
    server: &WorldServer,
    code: &str,
    user: &str,
    admin: bool,
    options: InterpreterOptions,
) -> Option<String> {
    run_program(server, code, user, admin, (None, false), options).await
}

async fn run_program(
    server: &WorldServer,
    code: &str,
    user: &str,
    admin: bool,
    (path, safe_terminal): (Option<&str>, bool),
    options: InterpreterOptions,
) -> Option<String> {
    let mut host = GreyHackInterpreter::start_in_terminal(
        &connect(server),
        user,
        path,
        safe_terminal,
        options,
        create_inline_provider(code),
    )
    .await
    .expect("the program starts")
    .with_admin(admin);

    match host.run().await {
        Ok(_) => None,
        Err(GreyHackError::Interpreter(InterpreterError::Runtime(error))) => {
            Some(error.to_string())
        }
        Err(other) => panic!("{other}"),
    }
}

pub async fn run_in_server_at_path(
    server: &WorldServer,
    code: &str,
    user: &str,
    admin: bool,
    path: &str,
    options: InterpreterOptions,
) -> Option<String> {
    run_program(server, code, user, admin, (Some(path), false), options).await
}

pub async fn run_in_server_at_safe_terminal(
    server: &WorldServer,
    code: &str,
    user: &str,
    admin: bool,
    path: &str,
    options: InterpreterOptions,
) -> Option<String> {
    run_program(server, code, user, admin, (Some(path), true), options).await
}

#[must_use]
pub fn connect(server: &WorldServer) -> ServerConnection {
    ServerConnection::open(&server.connect_on_tokio()).expect("the program connects")
}
