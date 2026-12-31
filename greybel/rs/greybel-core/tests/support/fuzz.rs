use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

use greybel_core::{Dialect, Parser, ParserOptions, Version};

pub const SOURCE_FRAGMENTS: &[&str] = &[
    "a",
    "b",
    "x1",
    "_",
    "é",
    "日本",
    "😀",
    "1",
    "2.5",
    ".5",
    "1e",
    "1e+",
    "1e3",
    ".",
    "..",
    "\"",
    "\"\"",
    "\"s\"",
    "'",
    " ",
    "\t",
    "\n",
    "\r",
    "\r\n",
    "\n\r",
    ";",
    ",",
    ":",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "+",
    "-",
    "*",
    "/",
    "%",
    "^",
    "=",
    "==",
    "!=",
    "<",
    "<=",
    ">",
    ">=",
    "+=",
    "-=",
    "@",
    "&",
    "|",
    "<<",
    ">>",
    ">>>",
    "//",
    "/*",
    "*/",
    "#",
    "#if",
    "#endif",
    "#else",
    "#import",
    "#include",
    "#envar",
    "#line",
    "#filename",
    "#inject",
    "//import",
    "//include",
    "debugger",
    "import_code",
    "if",
    "then",
    "else",
    "else if",
    "end",
    "end if",
    "while",
    "end while",
    "for",
    "in",
    "end for",
    "function",
    "end function",
    "return",
    "break",
    "continue",
    "and",
    "or",
    "not",
    "isa",
    "new",
    "null",
    "true",
    "false",
    "self",
    "repeat",
    "from",
];

pub type NamedParse = (&'static str, fn(&str));

pub const DEFAULT_INPUTS: usize = 3_000;

pub fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;

    *seed
}

pub fn generate_program(seed: &mut u64) -> String {
    let fragment_count = 1 + next(seed) % 24;
    let mut source = String::new();

    for _ in 0..fragment_count {
        source.push_str(
            SOURCE_FRAGMENTS[usize::try_from(next(seed) % SOURCE_FRAGMENTS.len() as u64)
                .expect("value fits the target integer type")],
        );
        if next(seed).is_multiple_of(3) {
            source.push(' ');
        }
    }

    source
}

pub fn parse_all_modes(dialect: Dialect, version: Version, source: &str) {
    for preserve_comments in [false, true] {
        let options = ParserOptions {
            version,
            preserve_comments,
            ..ParserOptions::new(dialect)
        };

        if let Ok(ast) = Parser::new(source, options.clone()).parse() {
            let _ = ast.to_string();
        }

        let output = Parser::new(source, options).parse_unsafe();
        let _ = output.ast.to_string();
    }
}

pub fn read_input_count() -> usize {
    std::env::var("FUZZ_INPUTS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_INPUTS)
}

pub fn panicking_inputs(input_count: usize, dialects: &[NamedParse]) -> Vec<String> {
    let location = Arc::new(Mutex::new(String::new()));
    let hook_location = Arc::clone(&location);
    let previous_hook = panic::take_hook();

    panic::set_hook(Box::new(move |info| {
        let site = info
            .location()
            .map(|panic_location| format!("{}:{}", panic_location.file(), panic_location.line()))
            .unwrap_or_default();

        *hook_location.lock().unwrap() = format!("{site}: {}", info.payload_as_str().unwrap_or(""));
    }));

    let mut failures: BTreeMap<String, (&str, String)> = BTreeMap::new();
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;

    for _ in 0..input_count {
        let source = generate_program(&mut seed);

        for &(name, parse) in dialects {
            if panic::catch_unwind(AssertUnwindSafe(|| parse(&source))).is_err() {
                let site = location.lock().unwrap().clone();
                let entry = failures.entry(site).or_insert((name, source.clone()));

                if source.len() < entry.1.len() {
                    *entry = (name, source.clone());
                }
            }
        }
    }

    panic::set_hook(previous_hook);

    failures
        .iter()
        .map(|(site, (dialect, source))| format!("{site}\n  {dialect}: {source:?}"))
        .collect()
}
