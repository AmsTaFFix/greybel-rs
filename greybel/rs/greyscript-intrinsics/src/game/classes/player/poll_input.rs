use std::rc::Rc;

use greybel_interpreter::{
    ArgContainer, Key, Native, NativeFuture, NativeOutput, NativeParam, Value, Vm,
};

use crate::game::client::login_encryption::LoginEncryption;
use crate::game::client::stopwatch;

pub static NATIVE: Native = Native::from_async_fn(None, POLL_INPUT_PARAMS, false, call);

fn call(vm: &mut Vm, _args: &ArgContainer) -> NativeFuture {
    if let Err(error) = LoginEncryption::deny_in(vm, "poll_input") {
        return NativeOutput::ready(Err::<Value, _>(error));
    }

    if stopwatch::elapsed_ms::<PollInputWatch>(vm).is_some_and(|ms| ms < 250) {
        return NativeOutput::ready(String::new());
    }

    stopwatch::restart::<PollInputWatch>(vm);

    let stdin = Rc::clone(vm.stdin());

    if let Some(snapshot) = stdin.read_snapshot() {
        return Box::pin(async move { NativeOutput::new(snapshot.await.unwrap_or_default()) });
    }

    Box::pin(async move {
        let result = stdin
            .try_read_key("")
            .await
            .ok()
            .flatten()
            .and_then(PollInputWatch::key_name)
            .unwrap_or_default();

        NativeOutput::new(result)
    })
}

struct PollInputWatch;

impl PollInputWatch {
    fn key_name(key: Key) -> Option<String> {
        match key {
            Key::Enter => Some("Enter".to_owned()),
            Key::Shift(_) | Key::Control(_) | Key::Alt(_) => None,
            key => super::format_input_key(key),
        }
    }
}

static POLL_INPUT_PARAMS: &[NativeParam] = &[];
