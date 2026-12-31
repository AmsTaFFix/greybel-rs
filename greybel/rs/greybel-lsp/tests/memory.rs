#![allow(unsafe_code)]

mod support;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicIsize, Ordering};

use greybel_lsp::types::{self as lsp, Request as _};
use serde_json::json;
use support::{Client, create_uri};

struct AllocationCounter;

static LIVE_BYTES: AtomicIsize = AtomicIsize::new(0);
static LIVE_BLOCKS: AtomicIsize = AtomicIsize::new(0);
static TEST_LOCK: Mutex<()> = Mutex::new(());

#[global_allocator]
static ALLOCATOR: AllocationCounter = AllocationCounter;

// SAFETY: every call forwards to `System` with the caller's arguments.
unsafe impl GlobalAlloc for AllocationCounter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };

        if !pointer.is_null() {
            LIVE_BYTES.fetch_add(layout.size().cast_signed(), Ordering::Relaxed);
            LIVE_BLOCKS.fetch_add(1, Ordering::Relaxed);
        }

        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) };

        LIVE_BYTES.fetch_sub(layout.size().cast_signed(), Ordering::Relaxed);
        LIVE_BLOCKS.fetch_sub(1, Ordering::Relaxed);
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let new_pointer = unsafe { System.realloc(pointer, layout, size) };

        if !new_pointer.is_null() {
            LIVE_BYTES.fetch_add(
                size.cast_signed() - layout.size().cast_signed(),
                Ordering::Relaxed,
            );
        }

        new_pointer
    }
}

#[derive(Debug, Clone, Copy)]
struct MemoryUsage {
    bytes: isize,
    blocks: isize,
}

impl MemoryUsage {
    fn measure() -> Self {
        Self {
            bytes: LIVE_BYTES.load(Ordering::Relaxed),
            blocks: LIVE_BLOCKS.load(Ordering::Relaxed),
        }
    }
}

fn create_library(name: &str, functions: usize) -> String {
    let mut text = String::new();

    for index in 0..functions {
        writeln!(
            text,
            "{name}_{index} = function(value, count)\n  total = value + count * {index}\n  items = [total, value, \"{name}\"]\n  return items.len + total\nend function"
        )
        .expect("writes");
    }

    text
}

const ENTRY: &str = "#include \"lib/first.src\"\n#include \"lib/second.src\"\nresult = first_1(1, 2) + second_2(3, 4)\nprint result\n";

#[test]
fn should_bound_memory_while_editing_an_entry_with_imports() {
    let _lock = TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let first = create_library("first", 400);
    let second = create_library("second", 400);
    let unrelated = create_library("unrelated", 400);
    let mut client = Client::start(&[
        ("main.src", ENTRY),
        ("lib/first.src", &first),
        ("lib/second.src", &second),
        ("tools/unrelated.src", &unrelated),
    ]);

    client.open("main.src", ENTRY);

    let open_usage = MemoryUsage::measure();
    let edit = |client: &mut Client, version: i32| {
        let text = if version % 2 == 0 {
            format!("{ENTRY}print 1\n")
        } else {
            ENTRY.to_owned()
        };

        client.change("main.src", version, &json!([{ "text": text }]));
        client
            .request_value(
                lsp::SemanticTokensRequest::METHOD.as_str(),
                json!({ "textDocument": { "uri": create_uri("main.src") } }),
            )
            .expect("tokens");
    };
    let cycles = 20;

    for version in 2..2 + cycles {
        edit(&mut client, version);
    }

    let after_first_cycles = MemoryUsage::measure();

    for version in 2 + cycles..2 + 2 * cycles {
        edit(&mut client, version);
    }

    let after_second_cycles = MemoryUsage::measure();

    assert!(
        (after_second_cycles.bytes - after_first_cycles.bytes).abs() <= 64 * 1024,
        "live memory grows: {after_first_cycles:?} → {after_second_cycles:?}"
    );
    assert!(
        (after_second_cycles.blocks - after_first_cycles.blocks).abs() <= 64,
        "allocations grow: {after_first_cycles:?} → {after_second_cycles:?}"
    );
    assert!(
        after_second_cycles.bytes <= open_usage.bytes + open_usage.bytes / 20,
        "the previous revision remains allocated: {open_usage:?} → {after_second_cycles:?}"
    );
}

#[test]
fn should_bound_memory_for_recent_reference_requests() {
    let _lock = TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let library = create_library("shared", 50);
    let callers: Vec<(String, String)> = (0..24)
        .map(|index| {
            (
                format!("callers/caller{index}.src"),
                format!(
                    "#include \"../lib/shared.src\"\n{}caller_{index} = shared_1(1, {index})\n",
                    create_library(&format!("caller{index}"), 120)
                ),
            )
        })
        .collect();
    let mut files: Vec<(&str, &str)> = vec![("lib/shared.src", &library)];

    files.extend(
        callers
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );

    let mut client = Client::start(&files);
    let mut usages = Vec::new();

    usages.push(MemoryUsage::measure());

    for (path, text) in &callers {
        let line = text.lines().count() - 1;

        client
            .request_value(
                lsp::ReferencesRequest::METHOD.as_str(),
                json!({
                    "textDocument": { "uri": create_uri(path) },
                    "position": { "line": line, "character": 1 },
                    "context": { "includeDeclaration": true }
                }),
            )
            .expect("references");
        usages.push(MemoryUsage::measure());
    }

    let bound = usages[10].bytes + usages[10].bytes / 10;

    assert!(
        usages[10..].iter().all(|usage| usage.bytes <= bound),
        "references keep more than the recent analyses: {:?}",
        usages.iter().map(|usage| usage.bytes).collect::<Vec<_>>()
    );
}
