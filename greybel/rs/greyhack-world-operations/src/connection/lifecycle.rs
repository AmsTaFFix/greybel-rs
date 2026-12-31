use std::rc::Rc;

use duplex_provider::Provider;
use duplex_transport::Driver;
use greyhack_behaviour::path;
use greyhack_world_core::{Access, AccessHandle, AccessKind};
use greyhack_world_programs::protocol::{
    EndProgram, GameServer, ObjectId, ProgramSession, ScriptFailure, StartProgram,
};

use super::Connection;
use crate::OperationError;

async fn start_program(
    state: &Rc<crate::server::ServerState>,
    world_state: &mut crate::server::ServerWorld,
    connection: &Connection,
    message: StartProgram<'static>,
    home: String,
    program_path: String,
    name: String,
) -> Result<ProgramSession, OperationError> {
    let world = &mut world_state.world;

    if !world.has_player() {
        return Err(OperationError::Script(ScriptFailure::ProgramEnded));
    }

    let computer = world.handle.player();
    let safe_terminal = message.safe_terminal
        && world
            .modules
            .core
            .computers
            .processes
            .is_in_safe_mode(computer)
            .await?;
    let pid = if world
        .modules
        .core
        .networks
        .topology
        .find_computer(computer)
        .await?
        .is_some()
    {
        world
            .modules
            .core
            .computers
            .processes
            .spawn_process(computer, &message.user, &name, None)
            .await?
    } else {
        0
    };
    let prev_ip = world
        .modules
        .core
        .networks
        .topology
        .read_public_ip(computer)
        .await?;
    let program = state.add_root(
        world_state,
        connection.id,
        Some((computer, pid)),
        ObjectId { id: 0 },
        safe_terminal,
    )?;
    let shell = world_state
        .trees
        .objects_by_connection(connection.id)
        .insert(AccessHandle {
            access: Access {
                computer,
                user: message.user.to_string(),
                ftp: false,
                prev_ip,
                bounces: 0,
            },
            kind: AccessKind::Shell,
        });

    let tree = world_state
        .trees
        .tree_by_program(program)
        .expect("the new root is indexed");

    world_state
        .trees
        .get_mut(tree)
        .expect("the new root tree exists")
        .set_session(program, shell);

    Ok(ProgramSession {
        program,
        shell,
        user: message.user.to_string(),
        home,
        path: program_path,
    })
}

pub(super) fn attach<D: Driver>(connection: &Rc<Connection>, provider: &Provider<GameServer, D>) {
    connection.operate(
        provider,
        async |state, connection, message: StartProgram<'static>| {
            let home = path::home(&message.user);
            let program_path = message
                .path
                .as_deref()
                .map_or_else(|| path::join(&home, "script"), str::to_owned);
            let name = path::file_name(&program_path).to_owned();

            state
                .cycle(
                    async |world_state| {
                        start_program(
                            state,
                            world_state,
                            connection,
                            message,
                            home,
                            program_path,
                            name,
                        )
                        .await
                    },
                    true,
                )
                .await
        },
    );
    connection.operate(provider, async |state, connection, message: EndProgram| {
        state
            .cycle(
                async |world_state| {
                    state
                        .end_program(world_state, connection.id, message.program, message.reason)
                        .await;
                },
                true,
            )
            .await;

        Ok(!state.has_programs(connection.id) && state.save().await)
    });
}
