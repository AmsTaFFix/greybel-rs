use std::cell::RefCell;
use std::future::Future;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use greybel_core::PositionEncoding;
use greybel_interpreter::bytecode::Op;
use greybel_interpreter::{
    InterpreterError, InterpreterOptions, Param, RunResult, RuntimeError, Scheduler, Value, Vm,
};
use greybel_test_support::editor::io::PrintLog;
use greybel_test_support::future::block_on;
use greybel_test_support::interpreter::test_api::{
    compile_program, create_interpreter_for_code, create_interpreter_with_options, run_code,
};
use greybel_test_support::interpreter::{CodeInterpreter, run_to_end};

pub fn run_for_error(code: &str) -> String {
    run_code(code).1.expect("fails").to_string()
}

pub fn run_for_output(code: &str) -> Vec<String> {
    let (output, error) = run_code(code);

    if let Some(error) = error {
        panic!("fails: {error}");
    }

    output
}

#[derive(Default)]
pub struct SliceScheduler {
    pub yields: usize,
}

impl Scheduler for SliceScheduler {
    fn batch_size(&self) -> usize {
        10
    }

    fn check_yield(&mut self, _: usize) -> bool {
        true
    }

    async fn yield_now(&mut self) {
        self.yields += 1;
    }
}

pub fn poll_once<S: Scheduler>(
    interpreter: &mut CodeInterpreter<S>,
) -> Poll<Result<RunResult, InterpreterError>> {
    let mut run = std::pin::pin!(interpreter.resume());

    run.as_mut().poll(&mut Context::from_waker(Waker::noop()))
}

type Response = Rc<RefCell<Option<Value>>>;

pub fn create_prompt_interpreter(code: &str) -> (CodeInterpreter, PrintLog, Response) {
    let (interpreter, output) = create_interpreter_for_code(code);
    let response: Response = Rc::default();
    let response_cell = Rc::clone(&response);
    let mut interpreter = interpreter.with_api(move |vm: &mut Vm| {
        let response_cell = Rc::clone(&response_cell);
        let prompt = vm.add_async_native([Param::new("question")], move |_, _| {
            let response = Rc::clone(&response_cell);

            std::future::poll_fn(move |_| match response.borrow_mut().take() {
                Some(value) => Poll::Ready(Ok(value)),
                None => Poll::Pending,
            })
        });

        vm.define("prompt", prompt);
    });

    block_on(interpreter.start()).expect("starts");

    (interpreter, output, response)
}

pub const PAUSED_FRAME: &str = r#"
        f = function(x)
          y = x * 2
          debugger
          print y
        end function
        f(5)
    "#;

pub const GARBAGE: &str = r#"
        make = function(n)
          return {"n": n, "items": [n, n + 1]}
        end function
        i = 0
        keep = []
        while i < 50000
          m = make(i)
          if i % 10000 == 0 then keep.push(m)
          i = i + 1
        end while
        print keep[4].items[1]
    "#;

pub fn create_started_interpreter(code: &str) -> (CodeInterpreter, PrintLog) {
    let (mut interpreter, output) = create_interpreter_for_code(code);

    block_on(interpreter.start()).expect("starts");

    (interpreter, output)
}

pub fn create_fetch_interpreter(code: &str) -> (CodeInterpreter, PrintLog) {
    let (interpreter, output) = create_interpreter_for_code(code);
    let interpreter = interpreter.with_api(|vm: &mut Vm| {
        let fetch = vm.add_async_native([], |_, _| create_delayed_future(Value::from(1.0)));

        vm.define("fetch", fetch);
    });

    (interpreter, output)
}

pub fn create_await_interpreter() -> (CodeInterpreter, PrintLog) {
    let (interpreter, output) = create_interpreter_for_code(
        "print now(1) + 1\nprint later(20) + 1\nf = function()\n  return broken\nend function\nprint f",
    );
    let interpreter = interpreter.with_api(|vm: &mut Vm| {
        let now = vm.add_async_native([Param::new("n")], |_, args| {
            let n = args.get("n").to_number();

            async move { Ok(Value::from(n)) }
        });
        let later = vm.add_async_native([Param::new("n")], |_, args| {
            create_delayed_future(Value::from(args.get("n").to_number() * 2.0))
        });
        let broken = vm.add_async_native([], |_, _| async { Err(RuntimeError::new("offline")) });

        vm.define("now", now);
        vm.define("later", later);
        vm.define("broken", broken);
    });

    (interpreter, output)
}

fn create_delayed_future(
    value: Value,
) -> impl std::future::Future<Output = Result<Value, greybel_interpreter::RuntimeError>> {
    let mut value = Some(value);
    let mut first = true;

    std::future::poll_fn(move |context| {
        if std::mem::take(&mut first) {
            context.waker().wake_by_ref();

            std::task::Poll::Pending
        } else {
            std::task::Poll::Ready(Ok(value.take().expect("polled once more")))
        }
    })
}

#[derive(Default)]
pub struct SharedState {
    pub value: Option<f64>,
    pub waker: Option<Waker>,
}

pub fn run_with_encoding(code: &str, encoding: PositionEncoding) -> Vec<String> {
    let options = InterpreterOptions {
        string_encoding: encoding,
        ..InterpreterOptions::new(std::rc::Rc::new(
            duplex_scheduler::ManualClock::new_constant(),
        ))
    };
    let (mut interpreter, output) = create_interpreter_with_options(code, options);

    run_to_end(&mut interpreter).expect("runs");

    output.take()
}

#[derive(Default)]
pub struct CountingScheduler {
    pub since_yield: usize,
    pub slices: Vec<usize>,
}

impl Scheduler for CountingScheduler {
    fn check_yield(&mut self, op_count: usize) -> bool {
        self.since_yield += op_count;

        self.since_yield >= 2048
    }

    async fn yield_now(&mut self) {
        self.slices.push(std::mem::take(&mut self.since_yield));
    }
}

pub const FOLDED_CODE: &str =
    "x = 2 * 3 + 1\ny = \"a\" + \"b\" + 1\nz = 10 / 4 - 2 ^ 3\nw = 1 < 2\nv = \"ab\" * 2";

pub fn has_slots(body: &str) -> bool {
    let program = compile_program(&format!("f = function(a)\n{body}\nend function"));
    let entry = program.code(program.entry());
    let template = entry.ops.iter().find_map(|op| match op {
        Op::Function { code, .. } => Some(*code),
        _ => None,
    });

    program.code(template.expect("a function")).slots.is_some()
}

pub struct SingleInstructionScheduler;

impl Scheduler for SingleInstructionScheduler {
    fn batch_size(&self) -> usize {
        1
    }

    fn check_yield(&mut self, _: usize) -> bool {
        true
    }

    fn yield_now(&mut self) -> impl Future<Output = ()> {
        let mut first = true;

        std::future::poll_fn(move |context| {
            if std::mem::take(&mut first) {
                context.waker().wake_by_ref();

                Poll::Pending
            } else {
                Poll::Ready(())
            }
        })
    }
}

pub fn enter_call(interpreter: &mut CodeInterpreter<SingleInstructionScheduler>) {
    while interpreter.vm().expect("started").stack_trace().len() < 2 {
        assert!(poll_once(interpreter).is_pending());
    }
}
