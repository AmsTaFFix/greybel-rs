use std::cell::Cell;
use std::rc::Rc;

use greybel_interpreter::{
    Api, InterpreterError, NativeFuture, NativeOutput, PrintOptions, RuntimeError, Sequence, Stdin,
    Stdout, Value, ValueMap, ValueType, Vm, native, natives,
};

use super::test_api::create_interpreter_for_code;
use super::{extract_runtime_error, run_to_end};
use crate::editor::io::PrintLog;

#[native]
pub fn log(vm: &mut Vm, value: &Value) {
    let text = vm.heap().display(value).to_string();

    if let Some(log) = vm.host_data::<PrintLog>() {
        log.borrow_mut().push(text);
    }
}

#[native]
pub fn add(a: f64, #[default(10)] b: f64) -> f64 {
    a + b
}

#[native(label = "greet")]
pub fn greet(#[name = "who"] name: &str, #[default("!")] suffix: &str) -> String {
    format!("hi {name}{suffix}")
}

#[native]
pub fn maybe(value: Option<f64>) -> Option<f64> {
    value.map(|value| value * 2.0)
}

#[native]
pub fn collect(vm: &mut Vm, item: &Value, #[default([])] items: &Value) -> Value {
    let Value::List(list) = items else {
        return Value::Null;
    };

    list.items_mut(vm.heap_mut()).push(item.clone());

    items.clone()
}

#[native]
pub fn fail(message: String) -> Result<(), RuntimeError> {
    Err(RuntimeError::new(message))
}

#[native(method)]
pub fn size(this: &ValueMap) -> usize {
    this.len()
}

#[native(method)]
pub fn first(this: &[Value], #[default(-1)] fallback: f64) -> Value {
    this.first().cloned().unwrap_or(fallback.into())
}

#[native]
pub async fn later(value: f64) -> f64 {
    value + 1.0
}

thread_local! {
    static YIELD_COUNT: Cell<usize> = const { Cell::new(0) };
}

pub fn take_yield_count() -> usize {
    YIELD_COUNT.with(|yield_count| yield_count.replace(0))
}

#[derive(Clone)]
pub struct SquareIterator {
    next: u32,
    count: u32,
}

impl Iterator for SquareIterator {
    type Item = f64;

    fn next(&mut self) -> Option<f64> {
        if self.next >= self.count {
            return None;
        }

        YIELD_COUNT.with(|yield_count| yield_count.set(yield_count.get() + 1));

        let next = self.next;

        self.next += 1;

        Some(f64::from(next * next))
    }
}

impl SquareIterator {
    fn create_sequence(count: i32) -> Sequence<Self> {
        let count = u32::try_from(count).unwrap_or(0);

        Sequence::new(Self { next: 0, count })
    }
}

#[native]
pub fn squares(count: i32) -> Sequence<SquareIterator> {
    SquareIterator::create_sequence(count)
}

#[native]
pub async fn async_squares(count: i32) -> Sequence<SquareIterator> {
    SquareIterator::create_sequence(count)
}

pub const BASE: Api = Api::new().set_globals(natives![log, add, "async" => later]);

pub const API: Api = Api::new()
    .set_includes(&[BASE])
    .set_globals(natives![
        "greetUser" => greet,
        maybe,
        collect,
        fail,
        squares,
        "asyncSquares" => async_squares
    ])
    .set_intrinsics(ValueType::Map, natives![size])
    .set_intrinsics(ValueType::List, natives![first]);

pub fn run_and_log(code: &str) -> (Vec<String>, Result<(), InterpreterError>) {
    run_and_log_with_api(code, API)
}

pub fn run_and_log_with_api(code: &str, api: Api) -> (Vec<String>, Result<(), InterpreterError>) {
    let log = PrintLog::default();
    let (interpreter, _) = create_interpreter_for_code(code);
    let mut interpreter = interpreter.with_host_data(Rc::clone(&log)).with_api(api);
    let result = run_to_end(&mut interpreter);

    (log.take(), result)
}

pub fn run_for_log(code: &str) -> Vec<String> {
    let (log, result) = run_and_log(code);

    result.expect("runs");

    log
}

pub fn run_for_error_message(code: &str) -> String {
    run_and_log(code).1.expect_err("fails").to_string()
}

pub fn run_for_failure(code: &str) -> RuntimeError {
    extract_runtime_error(run_and_log(code).1.expect_err("fails"))
}

#[native]
pub async fn user_input(
    #[host] stdin: Rc<dyn Stdin>,
    #[default("")] prompt: String,
    #[default(false)] masks_input: bool,
) -> Result<String, RuntimeError> {
    let echo = if masks_input {
        greybel_interpreter::Echo::Masked
    } else {
        greybel_interpreter::Echo::Visible
    };

    stdin
        .read_line(&prompt, echo)
        .await
        .map_err(|error| RuntimeError::new(error.to_string()))
}

#[native]
pub async fn user_key(#[host] stdin: Rc<dyn Stdin>) -> Result<String, RuntimeError> {
    stdin
        .read_key("")
        .await
        .map(|key| format!("{key:?}"))
        .map_err(|error| RuntimeError::new(error.to_string()))
}

#[native]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Native host extraction clones the VM's stdout handle"
)]
pub fn write(#[host] stdout: Rc<dyn Stdout>, text: &str) {
    stdout.print(
        text,
        PrintOptions {
            new_line: false,
            replace: false,
        },
    );
}

pub const IO: Api =
    Api::new().set_globals(natives!["userInput" => user_input, "userKey" => user_key, write]);

#[native]
pub fn request_yield(vm: &mut Vm) {
    vm.request_yield();
}

#[native]
pub fn truthy(value: bool) -> bool {
    value
}

#[native]
pub fn pairs(count: i32) -> indexmap::IndexMap<String, Vec<i32>> {
    (0..count)
        .map(|index| {
            (
                format!("k{index}"),
                vec![index; usize::try_from(index).unwrap_or(0)],
            )
        })
        .collect()
}

#[native(method)]
pub fn append(this: &mut Vec<Value>, value: Value) -> usize {
    this.push(value);

    this.len()
}

#[native]
pub async fn async_list(count: i32) -> Vec<i32> {
    (0..count).collect()
}

#[native]
pub fn deferred_exit() -> NativeFuture {
    Box::pin(async move {
        NativeOutput::with_vm(move |vm: &mut Vm| {
            vm.exit();

            Value::from(1.0)
        })
    })
}

#[native]
pub fn deferred(vm: &mut Vm, value: f64) -> NativeFuture {
    let stack = vm.stack_trace().len();

    Box::pin(async move {
        NativeOutput::with_vm(move |vm: &mut Vm| {
            #[allow(clippy::cast_precision_loss)]
            let items = vec![Value::from(value), Value::from(stack as f64)];

            Value::List(vm.heap_mut().add_list(items))
        })
    })
}
