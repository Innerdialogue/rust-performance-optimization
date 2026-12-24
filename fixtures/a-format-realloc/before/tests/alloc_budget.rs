//! Deterministic allocation budget gate.
//!
//! A counting global allocator records heap allocations and reallocations while
//! `render_log` runs. Counts are exact and repeatable across runs and machines,
//! so this gate never depends on wall-clock timing.

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};

use perf_a_log_render::Entry;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);

struct CountingAllocator;

// SAFETY: every method forwards to `System` with the same arguments and only
// updates atomic counters, so the `GlobalAlloc` contract is upheld by `System`.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        System.alloc(layout)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        REALLOCS.fetch_add(1, Ordering::Relaxed);
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

const LINES: usize = 1000;
/// Generous ceiling: a handful of allocations for the output buffer.
const BUDGET: usize = 32;

#[test]
fn render_log_stays_within_allocation_budget() {
    let entries: Vec<Entry<'static>> = (0..LINES)
        .map(|i| Entry {
            ts: 1_700_000_000 + i as u64,
            level: "INFO",
            message: "request completed",
        })
        .collect();

    ALLOCS.store(0, Ordering::Relaxed);
    REALLOCS.store(0, Ordering::Relaxed);
    let out = black_box(perf_a_log_render::render_log(black_box(&entries)));
    let allocs = ALLOCS.load(Ordering::Relaxed);
    let reallocs = REALLOCS.load(Ordering::Relaxed);
    let total = allocs + reallocs;

    assert_eq!(out.lines().count(), LINES, "output must contain every line");
    assert!(
        total <= BUDGET,
        "allocation budget exceeded: render_log performed {total} heap allocations ({allocs} allocations + {reallocs} reallocations) for {LINES} log lines; budget is {BUDGET}"
    );
}
