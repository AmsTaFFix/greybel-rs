use greybel_interpreter::{ArgContainer, Native, NativeFuture, NativeOutput, Value, Vm};

use super::find_shell;
use super::launch::{ChildLocation, ChildStart};
use crate::game::client::failure::format_failure;
use crate::game::client::login_encryption::LoginEncryption;
use crate::protocol::{LaunchOutcome, ShellStartTerminal};

pub static START_TERMINAL: Native = Native::from_async_fn(None, &[], true, start_terminal);

fn start_terminal(vm: &mut Vm, args: &ArgContainer) -> NativeFuture {
    let Some(access) = find_shell(vm, args.self_value(), "start_terminal") else {
        return NativeOutput::ready(Value::Null);
    };

    if let Err(error) = LoginEncryption::deny_in(vm, "start_terminal") {
        return NativeOutput::ready(Err::<Value, _>(error));
    }

    let Some((child, server)) = ChildStart::begin(vm) else {
        return NativeOutput::ready(false);
    };
    let request = server.send_shell_start_terminal(&ShellStartTerminal {
        program: child.game.program,
        shell: access.reference(),
    });

    Box::pin(async move {
        let outcome = match request {
            Ok(response) => response.await,
            Err(_) => return NativeOutput::new(false),
        };

        match outcome {
            Ok(LaunchOutcome::Program {
                session,
                source,
                source_map,
            }) => {
                let paths = ChildLocation {
                    current_folder: session.home.clone(),
                    launch_path: child.game.session.program_path.clone(),
                    program_path: child.game.session.program_path.clone(),
                };
                let child = ChildStart {
                    custom_object_reset: true,
                    terminal: true,
                    ..child
                };

                child
                    .enter(session, paths, source, source_map, Vec::new())
                    .await
            }
            Ok(LaunchOutcome::Failure(failure)) => match format_failure("start_terminal", &failure)
            {
                Ok(text) => NativeOutput::new(text),
                Err(error) => NativeOutput::new(Err::<Value, _>(error)),
            },
            Ok(LaunchOutcome::Refusal) | Err(_) => NativeOutput::new(false),
        }
    })
}
