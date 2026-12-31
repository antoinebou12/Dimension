//! Work for all cores, with results that do not depend on their number.

use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Does the same work on this thread and on `threads − 1` others.
pub(super) fn together<T: Send>(threads: usize, work: impl Fn() -> T + Sync) -> Vec<T> {
    // A browser has no `spawn`, and never gets there.
    if threads <= 1 {
        return vec![work()];
    }
    std::thread::scope(|scope| {
        let others: Vec<_> = (1..threads).map(|_| scope.spawn(&work)).collect();
        let mut results = vec![work()];
        for other in others {
            match other.join() {
                Ok(result) => results.push(result),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        results
    })
}

/// Splits the numbers below `count` into parts, and joins what `make` returns for them in order.
pub(super) fn in_order<T: Send>(
    threads: usize,
    count: usize,
    part: usize,
    make: impl Fn(Range<usize>) -> Vec<T> + Sync,
) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut mine = Vec::new();
        loop {
            let start = next.fetch_add(part, Ordering::Relaxed);
            if start >= count {
                return mine;
            }
            mine.push((start, make(start..(start + part).min(count))));
        }
    };
    let mut parts: Vec<(usize, Vec<T>)> = together(threads, work).into_iter().flatten().collect();
    parts.sort_unstable_by_key(|(start, _)| *start);
    parts.into_iter().flat_map(|(_, results)| results).collect()
}
