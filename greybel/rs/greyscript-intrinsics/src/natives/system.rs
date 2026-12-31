use std::rc::Rc;
use std::time::Duration;

use greybel_interpreter::value::CLASS_ID;
use greybel_interpreter::{
    Clock, FromVm, NativeFuture, NativeOutput, PrintOptions, RuntimeError, Sequence, Value, Vm,
    native,
};
use greybel_ms_intrinsics::natives::range::{self as base_range, NumberRange};
use greybel_ms_intrinsics::natives::system as base;

use crate::error::IntrinsicError;
use crate::game::{Game, LoginEncryption, Terminal};

const MIN_WAIT: f64 = 0.01_f32 as f64;
const MAX_WAIT: f64 = 300.0;
const ESCAPED_LINE_BREAK: &str = "\\n";

/// SSH codec output bypasses newline conversion. Replacing output flushes prior lines after the GUI rate limit
/// (`HelperScript.AddOutput` through `SendPendingPrint`).
#[native]
pub fn print(
    vm: &mut Vm,
    #[default("")] s: &Value,
    #[default(0)] replace_text: f64,
    #[default(1)] parse_newlines: f64,
) -> Option<NativeFuture> {
    let output = vm.heap().display(s).to_string();
    let output = if parse_newlines != 0.0 && !LoginEncryption::from_vm(vm).is_active() {
        output.replace(ESCAPED_LINE_BREAK, "\n")
    } else {
        output
    };
    let options = PrintOptions {
        new_line: true,
        replace: replace_text != 0.0,
    };
    let pause = options
        .replace
        .then(|| vm.host_data::<Game>()?.output.find_replacement_pause())
        .flatten();
    let stdout = Rc::clone(vm.stdout());

    let Some(pause) = pause else {
        stdout.print(&output, options);

        return None;
    };
    let clock = Rc::clone(vm.clock());

    Some(Box::pin(async move {
        clock.sleep(pause).await;
        stdout.print(&output, options);

        NativeOutput::new(Value::Null)
    }))
}

#[native]
pub async fn wait(
    #[host] clock: Rc<dyn Clock>,
    #[host] terminal: Terminal,
    #[default(1)] seconds: f64,
) -> Result<(), IntrinsicError> {
    if !(MIN_WAIT..=MAX_WAIT).contains(&seconds) {
        return Err(IntrinsicError::WaitOutOfRange);
    }

    terminal.send_after_pause().await;

    clock.sleep(Duration::from_secs_f64(seconds)).await;

    Ok(())
}

#[native]
pub fn hash(vm: &mut Vm, obj: Option<&Value>) -> Result<Option<f64>, IntrinsicError> {
    LoginEncryption::deny_in(vm, "hash")?;

    Ok(obj.map(|obj| base::hash(vm, obj)))
}

#[native]
pub fn range(
    #[default(0)] from: Option<f64>,
    #[default(0)] to: Option<f64>,
    step: &Value,
) -> Result<Sequence<NumberRange>, IntrinsicError> {
    let (Some(from), Some(to)) = (from, to) else {
        return Err(IntrinsicError::RangeNull);
    };

    let numeric_step = match step {
        Value::Number(step) => step.to_f64(),
        _ if to >= from => 1.0,
        _ => -1.0,
    };

    // Grey Hack casts the quotient to a signed 32-bit integer before adding one, so overflow reports `range() error`.
    if numeric_step != 0.0 && (to - from) / numeric_step >= f64::from(i32::MAX) {
        return Err(greybel_ms_intrinsics::IntrinsicError::Range.into());
    }

    Ok(base_range::range(from, to, step)?)
}

#[native]
pub fn r#typeof(
    vm: &mut Vm,
    #[name = "type_object"] value: &Value,
) -> Result<String, RuntimeError> {
    let class = match value {
        Value::Map(id) => vm
            .lookup_in_map(*id, &Value::from(CLASS_ID))?
            .map(|(class, _)| class),
        _ => None,
    };

    Ok(match class {
        Some(class) if !class.is_null() => vm.heap().display(class).to_string(),
        _ => value.type_name().to_owned(),
    })
}
