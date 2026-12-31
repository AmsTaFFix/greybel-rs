use std::hint::black_box;
use std::io;
use std::path::Path;
use std::rc::Rc;

use criterion::{Criterion, criterion_group, criterion_main};
use greybel_documents::{AsyncResourceProvider, Uri};
use greybel_interpreter::{Interpreter, InterpreterOptions, Param, RunResult, Value, Vm};
use greybel_test_support::editor::io::PrintLog;
use greybel_test_support::future::block_on;

const PROGRAMS: &[&str] = &[
    "fib",
    "loops",
    "collections",
    "objects",
    "strings",
    "closures",
    "natives",
];

struct Source(String);

impl AsyncResourceProvider for Source {
    async fn resolve(&self, target: &str) -> io::Result<Uri> {
        Ok(Uri::memory(target))
    }

    async fn resolve_relative(&self, _: &Uri, target: &str) -> io::Result<Uri> {
        Ok(Uri::memory(target))
    }

    async fn read(&self, _: &Uri) -> io::Result<Option<String>> {
        Ok(Some(self.0.clone()))
    }
}

type Bench = Interpreter<Source>;

fn read_source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("benches/programs/{name}.src"));

    std::fs::read_to_string(path).expect("benchmark program")
}

fn register_natives(vm: &mut Vm, print_log: &PrintLog) {
    let sink = Rc::clone(print_log);
    let print = vm.add_native([Param::new("value")], move |vm, args| {
        sink.borrow_mut()
            .push(vm.heap().display(args.get("value")).to_string());

        Ok(Value::Null)
    });
    let range = vm.add_native([Param::new("from"), Param::new("to")], |vm, args| {
        let (from, to) = (args.get("from").to_number(), args.get("to").to_number());
        let mut items = Vec::new();
        let mut number = from;

        while number <= to {
            items.push(Value::from(number));
            number += 1.0;
        }

        Ok(Value::List(vm.heap_mut().add_list(items)))
    });

    let ready = vm.add_async_native([Param::new("value")], |_, args| {
        let value = args.get("value").clone();

        async move { Ok(value) }
    });

    vm.define("print", print);
    vm.define("range", range);
    vm.define("ready", ready);
}

fn create_interpreter(name: &str, source: &str) -> (Bench, PrintLog) {
    let print_log = PrintLog::default();
    let sink = Rc::clone(&print_log);
    let options = InterpreterOptions {
        target: name.to_owned(),
        ..InterpreterOptions::new(std::rc::Rc::new(
            duplex_scheduler::ManualClock::new_constant(),
        ))
    };
    let interpreter = Interpreter::new(options, Source(source.to_owned()))
        .with_api(move |vm: &mut Vm| register_natives(vm, &sink));

    (interpreter, print_log)
}

fn run(interpreter: &mut Bench, print_log: &PrintLog) -> Vec<String> {
    assert_eq!(
        block_on(interpreter.run()).expect("runs"),
        RunResult::Complete
    );

    print_log.take()
}

fn bench(c: &mut Criterion) {
    let sources: Vec<_> = PROGRAMS
        .iter()
        .map(|name| (*name, read_source(name)))
        .collect();

    c.bench_function("compile/all", |b| {
        let mut interpreters: Vec<_> = sources
            .iter()
            .map(|(name, source)| create_interpreter(name, source).0)
            .collect();

        b.iter(|| {
            for interpreter in &mut interpreters {
                black_box(block_on(interpreter.compile()).expect("compiles"));
            }
        });
    });

    let mut group = c.benchmark_group("run");

    for (name, source) in &sources {
        let (mut interpreter, print_log) = create_interpreter(name, source);

        block_on(interpreter.compile()).expect("compiles");
        group.bench_function(*name, |b| {
            b.iter(|| black_box(run(&mut interpreter, &print_log)));
        });
    }

    group.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
