use greybel_interpreter::{
    ArgContainer, ContextEntry, ContextExit, Native, NativeFuture, NativeOutput, NativeParam, Pin,
    Value, Vm,
};
use greybel_test_support::editor::io::PrintLog;
use greybel_test_support::interpreter::test_api::{compile_program, create_interpreter_for_code};
use greybel_test_support::interpreter::{CodeInterpreter, run_to_end};

static CODE: &[NativeParam] = &[NativeParam::new("code")];

static START: Native = Native::from_async_fn(None, CODE, false, start);

fn start(_vm: &mut Vm, args: &ArgContainer) -> NativeFuture {
    let code = args.get("code").as_str().unwrap_or_default().to_owned();

    Box::pin(async move {
        NativeOutput::enter(move |vm| {
            let entry = vm.add_program(compile_program(&code));

            Ok(ContextEntry::new(entry, Vec::new(), |_vm, exit| {
                let exit_message = match exit {
                    ContextExit::Completion => "completion".to_owned(),
                    ContextExit::Termination => "termination".to_owned(),
                    ContextExit::Failure(error) => {
                        let lines: Vec<String> = error
                            .stack
                            .iter()
                            .map(|location| location.line.to_string())
                            .collect();

                        format!("failure at {}", lines.join(" "))
                    }
                };

                NativeOutput::ready(exit_message)
            }))
        })
    })
}

struct SharedValue(
    Value,
    #[expect(dead_code, reason = "only retains the map")] Pin,
);

pub fn register(vm: &mut Vm) {
    let start = vm.resolve_native_function(&START);
    let shared_native = vm.add_native([], |vm, _| {
        if let Some(shared_value) = vm.host_data::<SharedValue>() {
            return Ok(shared_value.0.clone());
        }

        let map = Value::Map(vm.heap_mut().add_map());
        let pin = vm.pin(map.clone());

        vm.set_host_data(SharedValue(map.clone(), pin));

        Ok(map)
    });

    vm.define("start", start);
    vm.define("shared", shared_native);
}

pub fn create_interpreter(code: &str) -> (CodeInterpreter, PrintLog) {
    let (interpreter, print_log) = create_interpreter_for_code(code);

    (interpreter.with_api(register), print_log)
}

pub fn run_for_output(code: &str) -> Vec<String> {
    let (mut interpreter, print_log) = create_interpreter(code);

    run_to_end(&mut interpreter).expect("runs");

    print_log.take()
}
