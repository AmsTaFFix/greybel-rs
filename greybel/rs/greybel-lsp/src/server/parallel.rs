//! Work on many files at once. Only a server that reads files itself uses it, as the client answers reads one by one.

use std::num::NonZero;
use std::sync::atomic::{AtomicUsize, Ordering};

const MAX_PARALLELISM: usize = 16;

/// That of a main thread on Linux and macOS: deep code recurses deeply.
const STACK_SIZE: usize = 8 * 1024 * 1024;

/// The results of `task` for every item, in their order.
pub(in crate::server) fn map_parallel<T: Sync, R: Send>(
    items: &[T],
    task: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let run = || {
        std::iter::from_fn(|| {
            let index = next.fetch_add(1, Ordering::Relaxed);

            Some((index, task(items.get(index)?)))
        })
        .collect::<Vec<_>>()
    };
    let thread_count = std::thread::available_parallelism()
        .map_or(1, NonZero::get)
        .min(MAX_PARALLELISM)
        .min(items.len());
    let mut results: Vec<(usize, R)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (1..thread_count)
            .filter_map(|_| {
                // The other threads do the work of one that does not start.
                std::thread::Builder::new()
                    .stack_size(STACK_SIZE)
                    .spawn_scoped(scope, run)
                    .ok()
            })
            .collect();
        let mut results = run();

        for handle in handles {
            match handle.join() {
                Ok(others) => results.extend(others),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }

        results
    });

    results.sort_unstable_by_key(|(index, _)| *index);

    results.into_iter().map(|(_, result)| result).collect()
}
