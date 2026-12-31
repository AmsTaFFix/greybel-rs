mod cache;
mod child_end;
mod child_start;

pub(crate) use cache::{CachedCode, LaunchCache, create_launch_key};
pub(super) use child_start::{ChildLocation, ChildStart};
use greybel_interpreter::{
    ArgContainer, Native, NativeDefault, NativeFuture, NativeOutput, NativeParam, Value, Vm,
};

use super::find_shell;
use crate::error::IntrinsicError;
use crate::game::client::failure::INVALID_SHELL;
use crate::game::client::login_encryption::LoginEncryption;
use crate::game::client::object;
use crate::protocol::{Failure, LaunchFailure, LaunchOutcome, ShellLaunch};

static LAUNCH_PARAMS: &[NativeParam] = &[
    NativeParam::new("path"),
    NativeParam::with_default("params", NativeDefault::String("")),
];

pub static LAUNCH: Native = Native::from_async_fn(None, LAUNCH_PARAMS, true, launch);

fn launch(vm: &mut Vm, args: &ArgContainer) -> NativeFuture {
    let invalid =
        || NativeOutput::ready(Err::<Value, _>(IntrinsicError::InvalidArguments("launch")));
    let path = args.get("path").as_str().filter(|path| !path.is_empty());
    let Some(path) = path.filter(|_| {
        object::find_method_object(vm, args.self_value(), "launch").is_some()
            && args.get("params").as_str().is_some()
    }) else {
        return invalid();
    };

    if let Err(error) = LoginEncryption::deny_in(vm, "launch") {
        return NativeOutput::ready(Err::<Value, _>(error));
    }

    let Some(access) = find_shell(vm, args.self_value(), "launch") else {
        return NativeOutput::ready(INVALID_SHELL);
    };

    let path = path.to_owned();
    let params: Vec<String> = args
        .get("params")
        .as_str()
        .map(|params| params.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_default();
    let Some((child, server)) = ChildStart::begin(vm) else {
        return NativeOutput::ready(false);
    };
    let request = server.send_shell_launch(&ShellLaunch {
        program: child.game.program,
        shell: access.reference(),
        path: path.clone().into(),
        params: params.clone().into(),
        current: child.game.session.current_path.clone().into(),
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
                    program_path: session.path.clone(),
                };

                child
                    .enter(session, paths, source, source_map, params)
                    .await
            }
            Ok(LaunchOutcome::Failure(Failure::Launch(LaunchFailure::GuiUnavailable))) => {
                NativeOutput::new("Error: Desktop GUI is not running.")
            }
            Ok(LaunchOutcome::Failure(_) | LaunchOutcome::Refusal) | Err(_) => {
                NativeOutput::new(false)
            }
        }
    })
}
